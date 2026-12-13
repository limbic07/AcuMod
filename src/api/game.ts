import { invoke } from "@tauri-apps/api/core";
import type { GameTextLanguage } from "../domain/gameText";

export type UiLanguage = "zh-CN" | "en";

export interface GameDirectoryStatus {
  path: string | null;
  isConfigured: boolean;
  isValid: boolean;
  message: string;
  executablePath: string | null;
  nativePcPath: string | null;
  configPath: string;
  source: string;
}

export interface GameTextSettings {
  language: GameTextLanguage;
}

export interface UiLanguageSettings {
  language: UiLanguage;
}

export function getGameDirectoryStatus(): Promise<GameDirectoryStatus> {
  return invoke<GameDirectoryStatus>("get_game_directory_status");
}

export function detectGameDirectory(): Promise<GameDirectoryStatus> {
  return invoke<GameDirectoryStatus>("detect_game_directory");
}

export function saveGameDirectory(path: string): Promise<GameDirectoryStatus> {
  return invoke<GameDirectoryStatus>("save_game_directory", { path });
}

export function getGameTextSettings(): Promise<GameTextSettings> {
  return invoke<GameTextSettings>("get_game_text_settings");
}

export function saveGameTextLanguage(language: GameTextLanguage): Promise<GameTextSettings> {
  return invoke<GameTextSettings>("save_game_text_language", { language });
}

/** 读取已保存的 Acumod 界面语言。 */
export function getUiLanguageSettings(): Promise<UiLanguageSettings> {
  return invoke<UiLanguageSettings>("get_ui_language_settings");
}

/** 保存 Acumod 界面语言设置。 */
export function saveUiLanguage(language: UiLanguage): Promise<UiLanguageSettings> {
  return invoke<UiLanguageSettings>("save_ui_language", { language });
}

/** 通过 Steam 协议启动 Monster Hunter: World。 */
export function launchGameViaSteam(): Promise<void> {
  return invoke<void>("launch_game_via_steam");
}
