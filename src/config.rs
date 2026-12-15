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
