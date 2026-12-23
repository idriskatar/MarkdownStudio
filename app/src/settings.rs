//! Kullanıcı ayarları (tema ve dil) diskte JSON olarak saklanır.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::theme::ThemeMode;

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    #[serde(default)]
    theme: String,
    #[serde(default)]
    language: String,
}

fn settings_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "MarkdownStudio", "MarkdownStudio")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

fn load_raw() -> Settings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default()
}

fn save_raw(data: &Settings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let _ = std::fs::write(path, json);
    }
}

pub fn load_theme() -> ThemeMode {
    ThemeMode::from_str(&load_raw().theme).unwrap_or(ThemeMode::System)
}

pub fn save_theme(theme: ThemeMode) {
    let mut data = load_raw();
    data.theme = theme.as_str().to_string();
    save_raw(&data);
}

pub fn load_language() -> Language {
    let raw = load_raw().language;
    if raw.is_empty() {
        Language::from_system()
    } else {
        Language::from_str(&raw).unwrap_or_else(Language::from_system)
    }
}

pub fn save_language(lang: Language) {
    let mut data = load_raw();
    data.language = lang.as_str().to_string();
    save_raw(&data);
}
