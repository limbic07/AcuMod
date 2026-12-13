use tauri_plugin_opener::OpenerExt;

use crate::{
    services::game::{self, GameDirectoryStatus, GameTextSettings, UiLanguageSettings},
    storage::config::{GameTextLanguage, UiLanguage},
};

const MHW_STEAM_LAUNCH_URL: &str = "steam://rungameid/582010";

/// 通过 Steam 协议启动 Monster Hunter: World（AppID 582010）。
#[tauri::command]
pub fn launch_game_via_steam(app: tauri::AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(MHW_STEAM_LAUNCH_URL, None::<String>)
        .map_err(|error| format!("无法通过 Steam 启动游戏，请确认已安装 Steam：{error}"))
}

#[tauri::command]
pub fn get_game_directory_status(app: tauri::AppHandle) -> Result<GameDirectoryStatus, String> {
    game::get_game_directory_status(&app)
}

#[tauri::command]
pub fn detect_game_directory(app: tauri::AppHandle) -> Result<GameDirectoryStatus, String> {
    game::detect_game_directory(&app)
}

#[tauri::command]
pub fn save_game_directory(
    app: tauri::AppHandle,
    path: String,
) -> Result<GameDirectoryStatus, String> {
    game::save_game_directory(&app, path)
}

/// 读取武器、防具等游戏内容名称使用的语言。
#[tauri::command]
pub fn get_game_text_settings(app: tauri::AppHandle) -> Result<GameTextSettings, String> {
    game::get_game_text_settings(&app)
}

/// 保存游戏内容名称语言；该设置可独立于 Acumod 界面语言自由组合。
#[tauri::command]
pub fn save_game_text_language(
    app: tauri::AppHandle,
    language: GameTextLanguage,
) -> Result<GameTextSettings, String> {
    game::save_game_text_language(&app, language)
}

/// 读取 Acumod 界面语言设置。
#[tauri::command]
pub fn get_ui_language_settings(app: tauri::AppHandle) -> Result<UiLanguageSettings, String> {
    game::get_ui_language_settings(&app)
}

/// 保存 Acumod 界面语言设置。
#[tauri::command]
pub fn save_ui_language(
    app: tauri::AppHandle,
    language: UiLanguage,
) -> Result<UiLanguageSettings, String> {
    game::save_ui_language(&app, language)
}
