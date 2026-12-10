#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{WebContext, WebViewBuilder};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_ICON_RGBA: &[u8] = include_bytes!("../../assets/icon_64.rgba");
const LOGO_SVG: &str = include_str!("../../assets/logo.svg");
const PAYLOAD_BYTES: &[u8] = include_bytes!(env!("YAMRUST_SETUP_PAYLOAD_PATH"));

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn make_app_icon() -> Option<Icon> {
    Icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64).ok()
}

fn default_install_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Programs")
        .join("YamRust")
}

#[cfg(target_os = "windows")]
fn wait_for_pid(pid: u32) {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
        fn CloseHandle(handle: isize) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if h != 0 {
            let _ = WaitForSingleObject(h, 15_000);
            let _ = CloseHandle(h);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn wait_for_pid(_pid: u32) {}

fn run_quiet_cmd(program: &str, args: &[&str]) {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output();
}

fn sanitize_rel_path(raw: &str) -> Option<PathBuf> {
    let p = Path::new(raw);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn extract_payload(dest_dir: &Path) -> Result<usize, String> {
    if PAYLOAD_BYTES.is_empty() {
        return Err("В установщик не встроен архив сборки (payload пуст)".to_string());
    }
    let mut dec = DeflateDecoder::new(PAYLOAD_BYTES);
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw)
        .map_err(|e| format!("Ошибка распаковки архива: {e}"))?;

    if raw.len() < 4 {
        return Err("Некорректный заголовок архива".to_string());
    }
    let mut cursor = 0usize;
    let count = u32::from_le_bytes(raw[cursor..cursor + 4].try_into().unwrap()) as usize;
    cursor += 4;

    fs::create_dir_all(dest_dir).map_err(|e| format!("Не удалось создать папку установки: {e}"))?;

    for _ in 0..count {
        if cursor + 2 > raw.len() {
            return Err("Повреждённый архив (длина пути)".to_string());
        }
        let path_len = u16::from_le_bytes(raw[cursor..cursor + 2].try_into().unwrap()) as usize;
        cursor += 2;
        if cursor + path_len + 8 > raw.len() {
            return Err("Повреждённый архив (заголовок файла)".to_string());
        }
        let rel_str = std::str::from_utf8(&raw[cursor..cursor + path_len])
            .map_err(|_| "Некорректная кодировка пути".to_string())?;
        cursor += path_len;
        let data_len = u64::from_le_bytes(raw[cursor..cursor + 8].try_into().unwrap()) as usize;
        cursor += 8;
        if cursor + data_len > raw.len() {
            return Err("Повреждённый архив (данные файла)".to_string());
        }
        let rel = sanitize_rel_path(rel_str)
            .ok_or_else(|| format!("Небезопасный путь в архиве: {rel_str}"))?;
        let target = dest_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать подпапку: {e}"))?;
        }
        fs::write(&target, &raw[cursor..cursor + data_len])
            .map_err(|e| format!("Не удалось записать {}: {e}", target.display()))?;
        cursor += data_len;
    }

    Ok(count)
}

fn ensure_data_dirs() {
    if let Some(cfg_dir) = dirs::config_dir() {
        let _ = fs::create_dir_all(cfg_dir.join("YamRust"));
    }
    if let Some(local_dir) = dirs::data_local_dir() {
        let _ = fs::create_dir_all(local_dir.join("YamRust").join("webview"));
        let _ = fs::create_dir_all(local_dir.join("YamRust").join("updates"));
    }
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join("YamRust.lnk"))
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| {
        d.join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("YamRust.lnk")
    })
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path, icon_path: &Path) {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut('{}'); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.IconLocation = '{}'; \
         $sc.Description = 'YamRust — Яндекс Музыка'; \
         $sc.Save()",
        esc(lnk_path),
        esc(target_exe),
        esc(work_dir),
        esc(icon_path)
    );
    run_quiet_cmd("powershell.exe", &["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
}

fn write_uninstall_registry(install_dir: &Path, uninstall_exe: &Path, icon_path: &Path) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YamRust";
    let dir_s = install_dir.to_string_lossy().into_owned();
    let uninst_cmd = format!("\"{}\" --uninstall", uninstall_exe.to_string_lossy());
    let icon_s = icon_path.to_string_lossy().into_owned();
    let entries = [
        ("DisplayName", "REG_SZ", "YamRust"),
        ("DisplayVersion", "REG_SZ", APP_VERSION),
        ("Publisher", "REG_SZ", "YamRust (anderryy)"),
        ("InstallLocation", "REG_SZ", &dir_s),
        ("UninstallString", "REG_SZ", &uninst_cmd),
        ("DisplayIcon", "REG_SZ", &icon_s),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ];
    for (name, kind, val) in entries {
        run_quiet_cmd(
            "reg.exe",
            &["add", key, "/v", name, "/t", kind, "/d", val, "/f"],
        );
    }
}

fn perform_install(install_dir: &Path, create_desktop_shortcut: bool) -> Result<PathBuf, String> {
    // Terminate running yamrust.exe before overwriting binary
    run_quiet_cmd("taskkill.exe", &["/IM", "yamrust.exe", "/F"]);
    std::thread::sleep(std::time::Duration::from_millis(250));

    extract_payload(install_dir)?;
    ensure_data_dirs();

    let exe_target = install_dir.join("yamrust.exe");
    let icon_path = install_dir.join("assets").join("icon.ico");
    let uninstall_exe = install_dir.join("uninstall.exe");
    if let Ok(cur) = std::env::current_exe() {
        if cur != uninstall_exe {
            let _ = fs::copy(&cur, &uninstall_exe);
        }
    }

    if let Some(sm) = start_menu_shortcut_path() {
        create_shortcut(&sm, &exe_target, install_dir, &icon_path);
    }
    if create_desktop_shortcut {
        if let Some(dk) = desktop_shortcut_path() {
            create_shortcut(&dk, &exe_target, install_dir, &icon_path);
        }
    }

    write_uninstall_registry(install_dir, &uninstall_exe, &icon_path);
    Ok(exe_target)
}

fn perform_uninstall(install_dir: &Path, wipe_user_data: bool) {
    run_quiet_cmd("taskkill.exe", &["/IM", "yamrust.exe", "/F"]);
    std::thread::sleep(std::time::Duration::from_millis(250));

    if let Some(dk) = desktop_shortcut_path() {
        let _ = fs::remove_file(dk);
    }
    if let Some(sm) = start_menu_shortcut_path() {
        let _ = fs::remove_file(sm);
    }
    run_quiet_cmd(
        "reg.exe",
        &[
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YamRust",
            "/f",
        ],
    );

    if wipe_user_data {
        if let Some(cfg_dir) = dirs::config_dir() {
            let _ = fs::remove_dir_all(cfg_dir.join("YamRust"));
        }
        if let Some(local_dir) = dirs::data_local_dir() {
            let _ = fs::remove_dir_all(local_dir.join("YamRust"));
        }
    }

    let _ = fs::remove_file(install_dir.join("yamrust.exe"));
    let _ = fs::remove_dir_all(install_dir.join("ui"));
    let _ = fs::remove_dir_all(install_dir.join("assets"));

    // Schedule delayed self-removal of uninstall.exe & install directory
    let dir_escaped = install_dir.to_string_lossy().replace('"', "");
    let mut cmd = Command::new("cmd.exe");
    cmd.args([
        "/C",
        &format!("ping 127.0.0.1 -n 3 >nul & rmdir /S /Q \"{dir_escaped}\""),
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.spawn();
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SetupIpc {
    Init,
    Drag,
    Close,
    BrowseDir { current: String },
    Install { path: String, desktop: bool, launch: bool },
    LaunchInstalled { path: String },
    Uninstall { remove_data: bool },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SetupOut<'a> {
    Ready {
        mode: &'a str,
        version: &'a str,
        default_dir: &'a str,
        has_payload: bool,
    },
    DirPicked { path: String },
    Done { message: &'a str, installed_exe: Option<&'a str> },
    Error { message: &'a str },
}

#[derive(Debug)]
enum SetupEvent {
    PushUi(String),
    Drag,
    Close,
}

#[cfg(target_os = "windows")]
fn apply_round_corners(window: &Window) {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }
    let hwnd = window.hwnd();
    let dark: u32 = 1;
    let round_corners: u32 = 2;
    let border_color: u32 = 0x001c_1c1c;
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, 20, &dark, 4);
        let _ = DwmSetWindowAttribute(hwnd, 33, &round_corners, 4);
        let _ = DwmSetWindowAttribute(hwnd, 34, &border_color, 4);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_round_corners(_window: &Window) {}

fn setup_html() -> String {
    format!(
        r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<title>YamRust Setup</title>
<style>
  :root {{
    color-scheme: dark;
    --bg: #111111;
    --panel: #1b1b1b;
    --panel-2: #242424;
    --ink: #f4f4f4;
    --muted: #8c8c8c;
    --rule: rgba(255,255,255,0.1);
  }}
  * {{ box-sizing: border-box; }}
  html, body {{
    margin: 0;
    height: 100%;
    background: var(--bg);
    color: var(--ink);
    font-family: "Segoe UI", system-ui, sans-serif;
    overflow: hidden;
    user-select: none;
  }}
  .wrap {{
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 18px 22px 22px;
    gap: 16px;
  }}
  .topbar {{
    display: flex;
    align-items: center;
    justify-content: space-between;
  }}
  .brand {{
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    font-size: 15px;
  }}
  .logo-box {{
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: #000;
    border: 1px solid var(--rule);
    display: grid;
    place-items: center;
    padding: 4px;
  }}
  .logo-box svg {{ width: 100%; height: 100%; display: block; }}
  .close-btn {{
    width: 30px;
    height: 30px;
    border-radius: 999px;
    border: 0;
    background: var(--panel);
    color: var(--ink);
    cursor: pointer;
    display: grid;
    place-items: center;
    font-size: 15px;
  }}
  .close-btn:hover {{ background: var(--panel-2); }}
  h1 {{ margin: 0; font-size: 22px; letter-spacing: -0.02em; }}
  .sub {{ margin: 4px 0 0; color: var(--muted); font-size: 13px; }}
  .card {{
    background: var(--panel);
    border: 1px solid var(--rule);
    border-radius: 14px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }}
  .field-label {{ font-size: 12px; color: var(--muted); margin-bottom: 4px; display: block; }}
  .path-row {{
    display: flex;
    gap: 8px;
  }}
  input[type="text"] {{
    flex: 1;
    height: 36px;
    padding: 0 12px;
    border-radius: 10px;
    border: 1px solid var(--rule);
    background: var(--bg);
    color: var(--ink);
    font-size: 13px;
    outline: 0;
  }}
  input[type="text"]:focus {{ border-color: var(--ink); }}
  .btn {{
    height: 38px;
    padding: 0 16px;
    border-radius: 999px;
    border: 0;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
  }}
  .btn--ghost {{
    background: var(--panel-2);
    color: var(--ink);
    border: 1px solid var(--rule);
  }}
  .btn--ghost:hover {{ background: #2d2d2d; }}
  .btn--primary {{
    background: var(--ink);
    color: #111111;
  }}
  .btn--primary:hover {{ opacity: 0.9; }}
  .btn:disabled {{ opacity: 0.45; cursor: default; }}
  .check-row {{
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    cursor: pointer;
  }}
  .status {{
    font-size: 13px;
    color: var(--muted);
    min-height: 18px;
  }}
  .status.is-err {{ color: #e27474; }}
  .footer {{
    margin-top: auto;
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }}
</style>
</head>
<body>
<div class="wrap">
  <div class="topbar" id="drag-bar">
    <div class="brand">
      <div class="logo-box">{LOGO_SVG}</div>
      <span>YamRust · v{APP_VERSION}</span>
    </div>
    <button class="close-btn" id="btn-close" aria-label="Закрыть">✕</button>
  </div>

  <div>
    <h1 id="title">Установка YamRust</h1>
    <p class="sub" id="subtitle">Будут созданы папки программы, ярлыки и чистые директории данных.</p>
  </div>

  <div class="card" id="install-card">
    <div>
      <label class="field-label" for="path-input">Папка установки</label>
      <div class="path-row">
        <input id="path-input" type="text" autocomplete="off">
        <button class="btn btn--ghost" id="btn-browse" type="button">Обзор</button>
      </div>
    </div>
    <label class="check-row"><input id="chk-desktop" type="checkbox" checked> Создать ярлык на рабочем столе</label>
    <label class="check-row"><input id="chk-launch" type="checkbox" checked> Запустить YamRust после установки</label>
  </div>

  <div class="card" id="uninstall-card" hidden>
    <p style="margin:0;font-size:13px;line-height:1.45;">Программа, ярлыки и запись в списке приложений Windows будут удалены.</p>
    <label class="check-row"><input id="chk-wipe-data" type="checkbox"> Удалить сохранённую сессию и кеш</label>
  </div>

  <div class="status" id="status"></div>

  <div class="footer">
    <button class="btn btn--ghost" id="btn-cancel" type="button">Отмена</button>
    <button class="btn btn--primary" id="btn-action" type="button">Установить</button>
  </div>
</div>
<script>
(function() {{
  function send(p) {{ window.ipc && window.ipc.postMessage(JSON.stringify(p)); }}
  const dragBar = document.getElementById("drag-bar");
  dragBar.addEventListener("mousedown", (e) => {{
    if (e.button === 0 && !e.target.closest("button")) send({{ cmd: "drag" }});
  }});
  document.getElementById("btn-close").onclick = () => send({{ cmd: "close" }});
  document.getElementById("btn-cancel").onclick = () => send({{ cmd: "close" }});

  const pathInp = document.getElementById("path-input");
  const statusEl = document.getElementById("status");
  const btnAction = document.getElementById("btn-action");
  let mode = "install";
  let doneExe = null;

  document.getElementById("btn-browse").onclick = () => {{
    send({{ cmd: "browse_dir", current: pathInp.value }});
  }};

  btnAction.onclick = () => {{
    if (doneExe) {{
      send({{ cmd: "launch_installed", path: doneExe }});
      return;
    }}
    btnAction.disabled = true;
    statusEl.className = "status";
    if (mode === "uninstall") {{
      statusEl.textContent = "Удаление файлов и ярлыков…";
      send({{ cmd: "uninstall", remove_data: document.getElementById("chk-wipe-data").checked }});
    }} else {{
      statusEl.textContent = "Распаковка файлов и настройка ярлыков…";
      send({{
        cmd: "install",
        path: pathInp.value,
        desktop: document.getElementById("chk-desktop").checked,
        launch: document.getElementById("chk-launch").checked
      }});
    }}
  }};

  window.__setupEvent = function(ev) {{
    if (!ev) return;
    if (ev.type === "ready") {{
      mode = ev.mode;
      pathInp.value = ev.default_dir || "";
      if (mode === "uninstall") {{
        document.getElementById("title").textContent = "Удаление YamRust";
        document.getElementById("subtitle").textContent = "Удаление клиента с компьютера.";
        document.getElementById("install-card").hidden = true;
        document.getElementById("uninstall-card").hidden = false;
        btnAction.textContent = "Удалить";
      }} else if (!ev.has_payload) {{
        statusEl.className = "status is-err";
        statusEl.textContent = "В бинарник не встроен архив сборки.";
        btnAction.disabled = true;
      }}
    }} else if (ev.type === "dir_picked") {{
      pathInp.value = ev.path;
    }} else if (ev.type === "done") {{
      statusEl.className = "status";
      statusEl.textContent = ev.message;
      btnAction.disabled = false;
      if (ev.installed_exe) {{
        doneExe = ev.installed_exe;
        btnAction.textContent = "Запустить";
        document.getElementById("btn-cancel").textContent = "Закрыть";
      }} else {{
        btnAction.textContent = "Готово";
        btnAction.onclick = () => send({{ cmd: "close" }});
      }}
    }} else if (ev.type === "error") {{
      btnAction.disabled = false;
      statusEl.className = "status is-err";
      statusEl.textContent = ev.message || "Ошибка";
    }}
  }};
  send({{ cmd: "init" }});
}})();
</script>
</body>
</html>"#
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a == "--silent");
    let uninstall = args.iter().any(|a| a == "--uninstall");
    let launch_after = args.iter().any(|a| a == "--launch");

    let mut wait_pid: Option<u32> = None;
    let mut dir_arg: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--wait-pid" && i + 1 < args.len() {
            wait_pid = args[i + 1].parse::<u32>().ok();
            i += 2;
        } else if args[i] == "--dir" && i + 1 < args.len() {
            dir_arg = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }

    if let Some(pid) = wait_pid {
        wait_for_pid(pid);
    }

    let install_dir = dir_arg.unwrap_or_else(|| {
        if uninstall {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(default_install_dir)
        } else {
            default_install_dir()
        }
    });

    if silent {
        if uninstall {
            perform_uninstall(&install_dir, false);
        } else if let Ok(exe) = perform_install(&install_dir, true) {
            if launch_after {
                let _ = Command::new(exe).spawn();
            }
        }
        return;
    }

    let event_loop = EventLoopBuilder::<SetupEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let web_dir = std::env::temp_dir().join("YamRustSetupWeb");
    let _ = fs::create_dir_all(&web_dir);
    let mut web_context = WebContext::new(Some(web_dir));

    let window = WindowBuilder::new()
        .with_title(if uninstall {
            "Удаление YamRust"
        } else {
            "Установка YamRust"
        })
        .with_decorations(false)
        .with_resizable(false)
        .with_window_icon(make_app_icon())
        .with_inner_size(LogicalSize::new(480.0, 420.0))
        .build(&event_loop)
        .expect("Failed to create setup window");
    apply_round_corners(&window);

    let html = setup_html();
    let ipc_proxy = proxy.clone();
    let def_dir_str = install_dir.to_string_lossy().into_owned();
    let mode_str = if uninstall { "uninstall" } else { "install" };

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_asynchronous_custom_protocol("setup".into(), move |_id, _req, responder| {
            responder.respond(
                Response::builder()
                    .status(200)
                    .header(CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(Cow::Owned(html.as_bytes().to_vec()))
                    .unwrap(),
            );
        })
        .with_url("setup://localhost/index.html")
        .with_ipc_handler(move |req| {
            let Ok(cmd) = serde_json::from_str::<SetupIpc>(req.body()) else {
                return;
            };
            match cmd {
                SetupIpc::Init => {
                    if let Ok(json) = serde_json::to_string(&SetupOut::Ready {
                        mode: mode_str,
                        version: APP_VERSION,
                        default_dir: &def_dir_str,
                        has_payload: !PAYLOAD_BYTES.is_empty(),
                    }) {
                        let _ = ipc_proxy.send_event(SetupEvent::PushUi(json));
                    }
                }
                SetupIpc::Drag => {
                    let _ = ipc_proxy.send_event(SetupEvent::Drag);
                }
                SetupIpc::Close => {
                    let _ = ipc_proxy.send_event(SetupEvent::Close);
                }
                SetupIpc::BrowseDir { current } => {
                    let p = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        let script = format!(
                            "Add-Type -AssemblyName System.Windows.Forms; \
                             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
                             $d.Description = 'Выберите папку установки YamRust'; \
                             $d.SelectedPath = '{}'; \
                             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}",
                            current.replace('\'', "''")
                        );
                        let mut c = Command::new("powershell.exe");
                        c.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
                        #[cfg(target_os = "windows")]
                        c.creation_flags(CREATE_NO_WINDOW);
                        if let Ok(out) = c.output() {
                            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !chosen.is_empty() {
                                let final_p = PathBuf::from(&chosen);
                                let suggested = if final_p
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .map(|s| s.eq_ignore_ascii_case("YamRust"))
                                    .unwrap_or(false)
                                {
                                    chosen
                                } else {
                                    final_p.join("YamRust").to_string_lossy().into_owned()
                                };
                                if let Ok(json) = serde_json::to_string(&SetupOut::DirPicked {
                                    path: suggested,
                                }) {
                                    let _ = p.send_event(SetupEvent::PushUi(json));
                                }
                            }
                        }
                    });
                }
                SetupIpc::Install {
                    path,
                    desktop,
                    launch,
                } => {
                    let p = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        let dir = PathBuf::from(path.trim());
                        match perform_install(&dir, desktop) {
                            Ok(exe) => {
                                if launch {
                                    let _ = Command::new(&exe).spawn();
                                    let _ = p.send_event(SetupEvent::Close);
                                    return;
                                }
                                let exe_s = exe.to_string_lossy().into_owned();
                                if let Ok(json) = serde_json::to_string(&SetupOut::Done {
                                    message: "YamRust успешно установлен.",
                                    installed_exe: Some(&exe_s),
                                }) {
                                    let _ = p.send_event(SetupEvent::PushUi(json));
                                }
                            }
                            Err(e) => {
                                if let Ok(json) = serde_json::to_string(&SetupOut::Error {
                                    message: &e,
                                }) {
                                    let _ = p.send_event(SetupEvent::PushUi(json));
                                }
                            }
                        }
                    });
                }
                SetupIpc::LaunchInstalled { path } => {
                    let _ = Command::new(path).spawn();
                    let _ = ipc_proxy.send_event(SetupEvent::Close);
                }
                SetupIpc::Uninstall { remove_data } => {
                    let dir = install_dir.clone();
                    let p = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        perform_uninstall(&dir, remove_data);
                        if let Ok(json) = serde_json::to_string(&SetupOut::Done {
                            message: "YamRust удалён с компьютера.",
                            installed_exe: None,
                        }) {
                            let _ = p.send_event(SetupEvent::PushUi(json));
                        }
                    });
                }
            }
        })
        .build(&window)
        .expect("Failed to build setup WebView");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(ev) => match ev {
                SetupEvent::PushUi(json) => {
                    let js = format!("window.__setupEvent && window.__setupEvent({json});");
                    let _ = webview.evaluate_script(&js);
                }
                SetupEvent::Drag => {
                    let _ = window.drag_window();
                }
                SetupEvent::Close => {
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
