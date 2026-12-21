//! Kullanıcı ayarları (tema) diskte JSON olarak saklanır.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme::ThemeMode;

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    #[serde(default)]
    theme: String,
}

fn settings_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "MarkdownStudio", "MarkdownStudio")
        .map(|dirs| dirs.config_dir().join("settings.json"))
}

pub fn load_theme() -> ThemeMode {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .and_then(|s| ThemeMode::from_str(&s.theme))
        .unwrap_or(ThemeMode::System)
}

pub fn save_theme(theme: ThemeMode) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let data = Settings {
        theme: theme.as_str().to_string(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&data) {
        let _ = std::fs::write(path, json);
    }
}
