use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub telegram_bot_token: String,
    pub telegram_chat_id: String,
    #[serde(default = "default_repo")]
    pub github_repo: String,
    #[serde(default = "default_interval")]
    pub check_interval_seconds: u64,
    #[serde(default = "default_initial_count")]
    pub initial_releases_count: usize,
    #[serde(default = "default_translate")]
    pub translate_to_ru: bool,
    #[serde(default)]
    pub github_token: Option<String>,
}

fn default_repo() -> String {
    "google-antigravity/antigravity-cli".to_string()
}

fn default_interval() -> u64 {
    1800 // 30 minutes
}

fn default_initial_count() -> usize {
    5
}

fn default_translate() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            telegram_bot_token: "YOUR_TELEGRAM_BOT_TOKEN".to_string(),
            telegram_chat_id: "YOUR_TELEGRAM_CHAT_ID".to_string(),
            github_repo: default_repo(),
            check_interval_seconds: default_interval(),
            initial_releases_count: default_initial_count(),
            translate_to_ru: default_translate(),
            github_token: None,
        }
    }
}

pub fn get_app_dir() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            // Check if directory is writable by checking config or parent
            let config_candidate = parent.join("config.json");
            if config_candidate.exists() || fs::OpenOptions::new().write(true).create(true).open(parent.join(".write_test")).is_ok() {
                let _ = fs::remove_file(parent.join(".write_test"));
                return parent.to_path_buf();
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = Path::new(&appdata).join("AntigravityMonitor");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }

    PathBuf::from(".")
}

pub fn get_config_path() -> PathBuf {
    get_app_dir().join("config.json")
}

pub fn load_config() -> Result<(Config, bool), String> {
    let path = get_config_path();
    if !path.exists() {
        let default_cfg = Config::default();
        let content = serde_json::to_string_pretty(&default_cfg)
            .map_err(|e| format!("Не удалось сериализовать конфигурацию: {}", e))?;
        fs::write(&path, content)
            .map_err(|e| format!("Не удалось создать файл конфигурации {:?}: {}", path, e))?;
        return Ok((default_cfg, true)); // true = newly created template
    }

    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Не удалось прочитать файл {:?}: {}", path, e))?;
    let config: Config = serde_json::from_str(&content)
        .map_err(|e| format!("Ошибка парсинга config.json ({:?}): {}", path, e))?;

    let is_placeholder = config.telegram_bot_token.contains("YOUR_TELEGRAM_BOT_TOKEN")
        || config.telegram_chat_id.contains("YOUR_TELEGRAM_CHAT_ID")
        || config.telegram_bot_token.trim().is_empty()
        || config.telegram_chat_id.trim().is_empty();

    Ok((config, is_placeholder))
}
