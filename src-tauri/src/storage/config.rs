use std::{
    fs,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::Manager;

static CONFIG_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum GameTextLanguage {
    #[default]
    SimplifiedChinese,
    TraditionalChinese,
    English,
}

/// Acumod 桌面端界面语言（独立于游戏文本语言，可在设置中分别切换）。
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum UiLanguage {
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeepSeekModel {
    #[default]
    V4Flash,
    V4Pro,
}

impl DeepSeekModel {
    pub fn api_name(self) -> &'static str {
        match self {
            Self::V4Flash => "deepseek-v4-flash",
            Self::V4Pro => "deepseek-v4-pro",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::V4Flash => "DeepSeek V4 Flash",
            Self::V4Pro => "DeepSeek V4 Pro",
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub game_directory: Option<String>,
    #[serde(default)]
    pub game_text_language: GameTextLanguage,
    #[serde(default)]
    pub ui_language: UiLanguage,
    #[serde(default)]
    pub deep_seek_model: DeepSeekModel,
}

pub fn path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|error| format!("Could not resolve app data directory: {error}"))?
        .join("config.json"))
}

pub fn load(app: &tauri::AppHandle) -> Result<AppConfig, String> {
    let config_path = path(app)?;

    if !config_path.exists() {
        return Ok(AppConfig::default());
    }

    let contents = fs::read_to_string(&config_path).map_err(|error| {
        format!(
            "Could not read config file {}: {error}",
            config_path.display()
        )
    })?;

    serde_json::from_str(&contents).map_err(|error| {
        format!(
            "Could not parse config file {}: {error}",
            config_path.display()
        )
    })
}

pub fn save(app: &tauri::AppHandle, config: &AppConfig) -> Result<(), String> {
    let _guard = CONFIG_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .map_err(|_| "配置写入锁不可用，请重启 Acumod 后重试。".to_string())?;
    let config_path = path(app)?;
    let config_dir = config_path
        .parent()
        .ok_or_else(|| "Could not resolve config directory.".to_string())?;

    fs::create_dir_all(config_dir).map_err(|error| {
        format!(
            "Could not create config directory {}: {error}",
            config_dir.display()
        )
    })?;

    let contents = serde_json::to_string_pretty(config)
        .map_err(|error| format!("Could not serialize config: {error}"))?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let temporary_path = config_dir.join(format!(".config.json.{stamp}.tmp"));
    fs::write(&temporary_path, contents).map_err(|error| {
        format!(
            "Could not write temp config file {}: {error}",
            temporary_path.display()
        )
    })?;
    if let Err(error) = fs::rename(&temporary_path, &config_path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!(
            "Could not replace config file {}: {error}",
            config_path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{AppConfig, DeepSeekModel, GameTextLanguage, UiLanguage};

    #[test]
    fn old_config_defaults_to_simplified_game_text() {
        let config = serde_json::from_str::<AppConfig>(r#"{"gameDirectory":"D:/MHW"}"#).unwrap();

        assert_eq!(
            config.game_text_language,
            GameTextLanguage::SimplifiedChinese
        );
        assert_eq!(config.ui_language, UiLanguage::ZhCn);
    }

    #[test]
    fn serializes_traditional_and_english_language_settings() {
        let config = AppConfig {
            game_directory: None,
            game_text_language: GameTextLanguage::TraditionalChinese,
            ui_language: UiLanguage::En,
            deep_seek_model: DeepSeekModel::V4Flash,
        };

        let json = serde_json::to_string(&config).unwrap();

        assert!(json.contains(r#""gameTextLanguage":"traditionalChinese""#));
        assert!(json.contains(r#""uiLanguage":"en""#));

        let en_config = AppConfig {
            game_directory: None,
            game_text_language: GameTextLanguage::English,
            ui_language: UiLanguage::En,
            deep_seek_model: DeepSeekModel::V4Flash,
        };
        let en_json = serde_json::to_string(&en_config).unwrap();
        assert!(en_json.contains(r#""gameTextLanguage":"english""#));
    }

    #[test]
    fn old_config_defaults_to_deepseek_v4_flash() {
        let config = serde_json::from_str::<AppConfig>(r#"{"gameDirectory":"D:/MHW"}"#).unwrap();

        assert!(matches!(config.deep_seek_model, DeepSeekModel::V4Flash));
    }
}
