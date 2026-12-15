//! Public desktop client. The browser only returns a short-lived authorization code.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::Url;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const CLIENT: &str = match option_env!("YAMRUST_CLIENT_ID") {
    Some(id) => id,
    None => "d48b9a9b7417432b9371cc57e6c4a57a",
};
const ADDRESS: &str = "127.0.0.1:48653";
const REDIRECT: &str = "http://127.0.0.1:48653/callback";
type Result<T> = std::result::Result<T, &'static str>;

fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| "Не удалось создать запрос входа")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn authorize(state: &str, verifier: &str) -> Url {
    let mut url = Url::parse("https://oauth.yandex.ru/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", CLIENT),
        ("redirect_uri", REDIRECT),
        ("scope", "login:info music:api-public"),
        ("force_confirm", "yes"),
        ("state", state),
        ("code_challenge_method", "S256"),
        (
            "code_challenge",
            &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
        ),
    ]);
    url
}

fn callback(request: &str, state: &str) -> Option<Result<String>> {
    let mut lines = request.lines();
    let target = lines
        .next()?
        .strip_prefix("GET /callback?")?
        .strip_suffix(" HTTP/1.1")?;
    let host = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("host"))?
        .1
        .trim();
    if host != ADDRESS {
        return None;
    }
    let url = Url::parse(&format!("{REDIRECT}?{target}")).ok()?;
    let mut params = url
        .query_pairs()
        .collect::<std::collections::HashMap<_, _>>();
    if params.remove("state")?.as_ref() != state {
        return None;
    }
    if params.contains_key("error") {
        return Some(Err("Вход отменён или Яндекс отклонил запрос."));
    }
    Some(
        params
            .remove("code")
            .filter(|c| !c.is_empty())
            .map(|s| s.into_owned())
            .ok_or("Яндекс не прислал код входа."),
    )
}

fn handle(stream: &mut TcpStream, state: &str) -> Option<Result<String>> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let mut reader = BufReader::new(stream.take(8192));
    let mut request = String::new();
    while !request.ends_with("\r\n\r\n") {
        if reader.read_line(&mut request).ok()? == 0 {
            return None;
        }
    }
    let result = callback(&request, state);
    let status = if result.is_some() {
        "200 OK"
    } else {
        "400 Bad Request"
    };
    let message = if matches!(result, Some(Ok(_))) {
        "Запрос получен. Вернитесь в YamRust, эту вкладку можно закрыть."
    } else {
        "Не удалось войти. Повторите вход в YamRust."
    };
    let _ = write!(stream, "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\n\r\n<!doctype html><html lang=ru><title>YamRust</title><style>body{{background:#080808;color:white;text-align:center;margin:35vh auto;font:18px system-ui}}</style><h1>YamRust</h1><p>{message}</p></html>");
    result
}

pub fn wait(cancel: &AtomicBool) -> Result<(String, String)> {
    let listener = TcpListener::bind(ADDRESS)
        .map_err(|_| "Порт 48653 занят. Закройте второй экземпляр YamRust и повторите вход.")?;
    listener
        .set_nonblocking(true)
        .map_err(|_| "Не удалось начать вход")?;
    let (state, verifier) = (random()?, random()?);
    if !super::open_url_in_system_browser(authorize(&state, &verifier).as_str()) {
        return Err("Не удалось открыть браузер по умолчанию.");
    }
    let until = Instant::now() + Duration::from_secs(300);
    while Instant::now() < until && !cancel.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                if let Some(result) = handle(&mut stream, &state) {
                    return result.map(|code| (code, verifier));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(40))
            }
            Err(_) => return Err("Ошибка локального подключения. Повторите вход."),
        }
    }
    Err("Время ожидания истекло. Повторите вход.")
}

pub async fn exchange(code: String, verifier: String) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Grant {
        access_token: String,
    }
    let error = "Не удалось завершить вход через Яндекс. Повторите попытку.";
    let grant = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(18))
        .build()
        .map_err(|_| error)?
        .post("https://oauth.yandex.ru/token")
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("client_id", CLIENT),
            ("code_verifier", &verifier),
            ("redirect_uri", REDIRECT),
        ])
        .send()
        .await
        .map_err(|_| error)?
        .error_for_status()
        .map_err(|_| error)?
        .json::<Grant>()
        .await
        .map_err(|_| error)?;
    Ok(grant.access_token)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_redirect_and_pkce() {
        let verifier = random().unwrap();
        let url = authorize("nonce", &verifier);
        assert!(!url.as_str().contains(&verifier));
        assert!(url
            .query_pairs()
            .any(|(k, v)| k == "redirect_uri" && v == REDIRECT));
        let req =
            format!("GET /callback?state=nonce&code=123%2B HTTP/1.1\r\nHost: {ADDRESS}\r\n\r\n");
        assert_eq!(callback(&req, "nonce"), Some(Ok("123+".into())));
        assert!(callback(&req, "other").is_none());
        assert!(callback(&req.replace(ADDRESS, "other"), "nonce").is_none());
        assert!(callback(&req.replace("callback", "else"), "nonce").is_none());
        assert!(callback(&req.replace("code=", "error="), "nonce")
            .unwrap()
            .is_err());
    }
    #[test]
    fn loopback_returns_code_without_echoing_it() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut browser = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        write!(
            browser,
            "GET /callback?state=x&code=testcode HTTP/1.1\r\nHost: {ADDRESS}\r\n\r\n"
        )
        .unwrap();
        assert_eq!(
            handle(&mut listener.accept().unwrap().0, "x"),
            Some(Ok("testcode".into()))
        );
        let mut reply = String::new();
        browser.read_to_string(&mut reply).unwrap();
        assert!(reply.contains("200 OK") && !reply.contains("testcode"));
    }
}
