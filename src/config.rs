use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub token: Option<String>,
    pub volume: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            token: None,
            volume: 0.8,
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
