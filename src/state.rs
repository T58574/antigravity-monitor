use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use crate::config::get_app_dir;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct State {
    pub seen_tags: HashSet<String>,
    #[serde(default)]
    pub last_check_time: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

pub fn get_state_path() -> PathBuf {
    get_app_dir().join("state.json")
}

pub fn load_state() -> State {
    let path = get_state_path();
    if !path.exists() {
        return State::default();
    }

    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(state) = serde_json::from_str::<State>(&content) {
            return state;
        }
    }

    State::default()
}

pub fn save_state(state: &State) -> Result<(), String> {
    let path = get_state_path();
    let content = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Ошибка сериализации state: {}", e))?;
    fs::write(&path, content)
        .map_err(|e| format!("Не удалось сохранить state.json ({:?}): {}", path, e))
}
