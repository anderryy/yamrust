use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_volume() -> f32 {
    0.8
}

fn default_true() -> bool {
    true
}

fn default_crossfade() -> f32 {
    2.0
}

fn default_speed() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[cfg_attr(windows, serde(default, with = "protected_token"))]
    pub token: Option<String>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub discord_rpc: bool,
    #[serde(default = "default_crossfade")]
    pub crossfade_secs: f32,
    #[serde(default)]
    pub normalize_volume: bool,
    #[serde(default)]
    pub inline_wave_lyrics: bool,
    #[serde(default)]
    pub eq_bands: [f32; 5],
    #[serde(default = "default_speed")]
    pub playback_speed: f32,
    #[serde(default)]
    pub autostart: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            token: None,
            volume: 0.8,
            minimize_to_tray: false,
            discord_rpc: true,
            crossfade_secs: 2.0,
            normalize_volume: false,
            inline_wave_lyrics: false,
            eq_bands: [0.0; 5],
            playback_speed: 1.0,
            autostart: false,
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("YamRust").join("config.json"))
}

fn legacy_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("yamrust").join("config.json"))
}

pub fn local_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("YamRust")
}

pub fn load_config() -> AppConfig {
    if let Some(path) = config_path() {
        if let Ok(text) = fs::read_to_string(&path) {
            return serde_json::from_str(&text).unwrap_or_default();
        }
    }
    if let Some(legacy) = legacy_config_path() {
        if let Ok(text) = fs::read_to_string(&legacy) {
            let cfg: AppConfig = serde_json::from_str(&text).unwrap_or_default();
            save_config(&cfg);
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_config(cfg: &AppConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

#[cfg(windows)]
mod protected_token {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde::{Deserialize, Deserializer, Serializer};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use windows::Win32::System::Memory::LocalFree;

    fn dpapi(mut data: Vec<u8>, protect: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len().try_into().ok()?,
            pbData: data.as_mut_ptr(),
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        // The input stays live throughout the call. DPAPI owns the returned
        // allocation until we copy it and release it with LocalFree.
        unsafe {
            let ok = if protect {
                CryptProtectData(
                    &input,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    None,
                    None,
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            };
            if !ok.as_bool() || output.pbData.is_null() {
                return None;
            }
            let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData as isize);
            Some(result)
        }
    }

    pub fn serialize<S: Serializer>(token: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
        let Some(token) = token else {
            return s.serialize_none();
        };
        let protected = dpapi(token.as_bytes().to_vec(), true)
            .ok_or_else(|| serde::ser::Error::custom("Не удалось защитить токен"))?;
        s.serialize_str(&format!("dpapi:{}", STANDARD.encode(protected)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
        Ok(Option::<String>::deserialize(d)?.and_then(|token| {
            let Some(encoded) = token.strip_prefix("dpapi:") else {
                return Some(token);
            };
            String::from_utf8(dpapi(STANDARD.decode(encoded).ok()?, false)?).ok()
        }))
    }

    #[test]
    fn migrates_old_session_on_save() {
        use super::AppConfig;
        let cfg: AppConfig = serde_json::from_str(r#"{"token":"test-only-session"}"#).unwrap();
        let text = serde_json::to_string(&cfg).unwrap();
        assert!(text.contains("dpapi:") && !text.contains("test-only-session"));
        assert_eq!(
            serde_json::from_str::<AppConfig>(&text).unwrap().token,
            cfg.token
        );
    }
}
