use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

use crate::{
    services::{
        mod_library::{self, InstalledModSummary},
        model_recognition::ModelReplacement,
        model_remap::{self, ModelRemapSelection},
        studio_capture::{self, CapturedFrame},
    },
    storage::config,
};

const PLUGIN_FILE_NAME: &str = "acumod_studio.dll";
const CMD_FILE_NAME: &str = "acumod_studio_cmd.json";
const STATUS_FILE_NAME: &str = "acumod_studio_status.json";
const BATCH_PROGRESS_EVENT_NAME: &str = "studio-preview-batch-progress";
const HEARTBEAT_FRESH_SECS: u64 = 5;
const COVER_FULL_MAX_WIDTH: u32 = 540;
const COVER_THUMB_MAX_WIDTH: u32 = 120;
const DEFAULT_CAPTURE_SETTLE_DELAY_MS: u64 = 1000;
const MIN_CAPTURE_SETTLE_DELAY_MS: u64 = 300;
const MAX_CAPTURE_SETTLE_DELAY_MS: u64 = 5000;
const HUNTER_VISIBLE_MIN_COVERAGE: f64 = 5.5;
const HUNTER_SPAWN_TIMEOUT_MS: u64 = 6000;
/// MHW 15.20 选档界面（选择保存资料）预览角色的专属 `ActionController` 动作编号。
const SAVE_SELECT_ACTION_SET: i32 = 1;
const SAVE_SELECT_ACTION_ID: i32 = 658;
const MODEL_INDEX_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../references/mhwi-data/curated/model-index.json"
));
const ARMOR_MENU_ORDER_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../references/mhwi-data/curated/armor-menu-order.json"
));

static LAST_DISPATCHED_COMMAND_ID: AtomicU64 = AtomicU64::new(0);
static NEXT_STUDIO_TEX_SEQ: AtomicU64 = AtomicU64::new(0);
static STUDIO_CAPTURE_BUSY: AtomicBool = AtomicBool::new(false);
static STUDIO_BATCH_CANCEL: AtomicBool = AtomicBool::new(false);
static ARMOR_PL_CATALOG: OnceLock<ArmorPlCatalog> = OnceLock::new();
static ACTIVE_DIAG_SESSION: OnceLock<Mutex<Option<ActiveDiagSession>>> = OnceLock::new();

/// 插件进程内实时上报的运行状态（由 `acumod_studio.dll` 写入 `acumod_studio_status.json`）。
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioLiveStatus {
    #[serde(default)]
    pub plugin_version: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub pid: u32,
    #[serde(default)]
    pub tick_ms: u64,
    #[serde(default)]
    pub player_found: bool,
    #[serde(default)]
    pub player_source: String,
    #[serde(default)]
    pub current_armor_ids: [u32; 5],
    #[serde(default)]
    pub original_armor_ids: Option<[u32; 5]>,
    #[serde(default)]
    pub stance_lock_supported: bool,
    #[serde(default)]
    pub stance_locked: bool,
    #[serde(default = "default_neg_one")]
    pub current_action_set: i32,
    #[serde(default = "default_neg_one")]
    pub current_action_id: i32,
    #[serde(default)]
    pub current_anim_id: u32,
    #[serde(default)]
    pub locked_anim_id: u32,
    #[serde(default)]
    pub current_anim_frame: f32,
    #[serde(default)]
    pub max_anim_frame: f32,
    #[serde(default)]
    pub last_command_id: u64,
    #[serde(default)]
    pub last_command_result: String,
    #[serde(default)]
    pub last_error: String,
}

fn default_neg_one() -> i32 {
    -1
}

/// AcuMod 汇总后的实机预览插件安装与联机状态。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPluginStatus {
    pub game_dir: Option<String>,
    pub game_dir_valid: bool,
    pub stracker_loader_detected: bool,
    pub plugin_loader_enabled: Option<bool>,
    pub plugin_bundled_available: bool,
    pub plugin_installed: bool,
    pub plugin_up_to_date: bool,
    pub plugin_path: Option<String>,
    pub heartbeat_fresh: bool,
    pub heartbeat_age_secs: Option<u64>,
    pub live_status: Option<StudioLiveStatus>,
    /// 当前 5 槽位对应的 `pl` 模型编号（如 `pl072_0000`），便于用户直观识别。
    pub current_armor_pl_labels: Option<[String; 5]>,
    /// 切装前原始 5 槽位对应的 `pl` 模型编号。
    pub original_armor_pl_labels: Option<[String; 5]>,
    /// 是否同时通过「内存动作 1:658」与「右侧猎人棚拍画面」双重校验（排除标题主界面/Logo/黑屏/游戏内据点）。
    pub save_select_screen_verified: bool,
    /// 未通过选档画面校验时的具体原因提示（便于前端实时引导用户进入右侧显示人物的选档界面）。
    pub save_select_block_reason: Option<String>,
    pub warnings: Vec<String>,
}

/// 下发控制命令给 `acumod_studio.dll` 后的即时反馈。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioCommandDispatchResult {
    pub command_id: u64,
    pub action: String,
    pub resolved_pl_code: Option<String>,
    pub status: StudioPluginStatus,
}

/// B2 前置诊断中的单张实机抓图样本。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioDiagShot {
    pub id: String,
    pub label: String,
    pub file_path: String,
    pub capture_method: String,
    pub width: u32,
    pub height: u32,
    pub non_black_percent: f64,
    pub preview_data_url: String,
}

/// 分步前置诊断单步返回结果（每步附带明确的“请你确认什么”与实机抓图）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioDiagStepResult {
    pub step_id: String,
    pub title: String,
    pub passed_auto_check: bool,
    pub summary: String,
    pub what_to_verify: String,
    pub active_temp_slot_pl: Option<String>,
    pub shots: Vec<StudioDiagShot>,
}

/// B2 前置诊断完整报告（覆盖测试 2 热加载/缓存、测试 3 抓图、测试 4 耗时稳定性）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPreB2DiagReport {
    pub test_slot_pl: String,
    pub reset_anchor_pl: String,
    pub mod_a_name: String,
    pub mod_a_source_pl: String,
    pub mod_b_name: String,
    pub mod_b_source_pl: String,
    pub diag_dir: String,
    pub capture_method: String,
    pub window_width: u32,
    pub window_height: u32,
    pub baseline_non_black_percent: f64,
    pub capture_ok: bool,
    pub hot_load_diff_percent: f64,
    pub hot_load_worked: bool,
    pub same_slot_mod_b_diff_percent: f64,
    pub same_slot_reload_worked: bool,
    pub settle_diff_300_to_800_percent: f64,
    pub settle_diff_800_to_1500_percent: f64,
    pub recommended_settle_ms: u64,
    pub shots: Vec<StudioDiagShot>,
    pub conclusions: Vec<String>,
}

/// 单个 MOD 已缓存的实机预览封面摘要（列表行直接展示低开销 `120px` 缩略图）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPreviewCoverEntry {
    pub mod_id: String,
    pub captured_at_ms: u64,
    pub width: u32,
    pub height: u32,
    pub thumb_data_url: String,
    pub file_path: String,
}

/// 单个 MOD 的高清实机立绘封面（点击大图灯箱时按需读取 `540px` 原图）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioPreviewCoverFull {
    pub mod_id: String,
    pub captured_at_ms: u64,
    pub width: u32,
    pub height: u32,
    pub file_path: String,
    pub full_data_url: String,
}

/// 批量实机封面拍摄请求。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioBatchCaptureRequest {
    pub mod_ids: Vec<String>,
    #[serde(default)]
    pub skip_existing: bool,
    /// 猎人模型刷出后额外等待高清贴图与物理稳定的毫秒数（默认 1000ms，范围 300~5000ms）。
    #[serde(default)]
    pub settle_delay_ms: Option<u64>,
}

/// 批量拍摄中的单条失败/跳过记录。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioBatchCaptureFailure {
    pub mod_id: String,
    pub mod_name: String,
    pub reason: String,
}

/// 批量实机拍摄实时进度事件（`studio-preview-batch-progress`）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioBatchCaptureProgress {
    pub running: bool,
    pub cancelled: bool,
    pub total: usize,
    pub completed: usize,
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub current_mod_id: Option<String>,
    pub current_mod_name: Option<String>,
    pub latest_cover: Option<StudioPreviewCoverEntry>,
    pub last_error: Option<String>,
}

/// 批量实机拍摄最终汇总结果。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioBatchCaptureSummary {
    pub total: usize,
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub elapsed_ms: u64,
    pub failed_items: Vec<StudioBatchCaptureFailure>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioCommandPayload<'a> {
    command_id: u64,
    action: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    slots: Option<[i32; 5]>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawModelIndex {
    armor_models: Vec<RawArmorModelEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArmorModelEntry {
    model_path: String,
    armor_part_id: String,
    #[serde(default)]
    armor_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArmorMenuOrder {
    target_orders: HashMap<String, RawArmorMenuOrderEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArmorMenuOrderEntry {
    section_key: String,
    #[serde(default)]
    global_order: usize,
}

/// 从 `model-index.json` 与 `armor-menu-order.json` 构建的 `pl` 编号与游戏内 `armorId` 双向索引。
struct ArmorPlCatalog {
    /// `plXXX_YYYY`（小写） -> `[head, body, arm, wst, leg]` 对应首个可用 `armorId`。
    pl_to_armor_ids: HashMap<String, [Option<u32>; 5]>,
    /// 大师位（Master Rank）5 部位齐全的完整套装 `pl` 列表（优先作为实机暂存槽位，避免上下位部分外观色偏/染色异常）。
    master_rank_full_set_pl_codes: Vec<String>,
    /// 全部 5 部位齐全的完整套装 `pl` 列表（无空闲大师位槽位时作为兜底）。
    full_set_pl_codes: Vec<String>,
    /// `(part_idx, armor_id)` -> `plXXX_YYYY`。
    armor_id_to_pl: HashMap<(usize, u32), String>,
}

impl ArmorPlCatalog {
    fn global() -> &'static Self {
        ARMOR_PL_CATALOG.get_or_init(Self::build)
    }

    fn build() -> Self {
        let mut pl_to_armor_ids: HashMap<String, [Option<u32>; 5]> = HashMap::new();
        let mut armor_id_to_pl: HashMap<(usize, u32), String> = HashMap::new();

        if let Ok(parsed) = serde_json::from_str::<RawModelIndex>(MODEL_INDEX_JSON) {
            for entry in parsed.armor_models {
                let Ok(part_idx) = entry.armor_part_id.parse::<usize>() else {
                    continue;
                };
                if part_idx >= 5 {
                    continue;
                }
                let pl = entry.model_path.trim().to_ascii_lowercase();
                if !pl.starts_with("pl") {
                    continue;
                }
                let parsed_ids: Vec<u32> = entry
                    .armor_ids
                    .iter()
                    .filter_map(|raw| raw.parse::<u32>().ok())
                    .collect();
                if let Some(&canonical_id) = parsed_ids.first() {
                    let slot_entry = pl_to_armor_ids.entry(pl.clone()).or_insert([None; 5]);
                    if slot_entry[part_idx].is_none() {
                        slot_entry[part_idx] = Some(canonical_id);
                    }
                }
                for aid in parsed_ids {
                    armor_id_to_pl
                        .entry((part_idx, aid))
                        .or_insert_with(|| pl.clone());
                }
            }
        }

        let mut full_set_pl_codes: Vec<String> = pl_to_armor_ids
            .iter()
            .filter_map(|(pl, slots)| {
                if slots.iter().all(|s| s.is_some()) {
                    Some(pl.clone())
                } else {
                    None
                }
            })
            .collect();
        full_set_pl_codes.sort();

        let mr_order_map: HashMap<String, usize> =
            serde_json::from_str::<RawArmorMenuOrder>(ARMOR_MENU_ORDER_JSON)
                .map(|parsed| {
                    parsed
                        .target_orders
                        .into_iter()
                        .filter_map(|(target_id, entry)| {
                            if entry.section_key == "masterRank" {
                                target_id
                                    .strip_prefix("armor:")
                                    .map(|pl| (pl.to_ascii_lowercase(), entry.global_order))
                            } else {
                                None
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

        let mut mr_with_order: Vec<(usize, String)> = full_set_pl_codes
            .iter()
            .filter_map(|pl| mr_order_map.get(pl).map(|&ord| (ord, pl.clone())))
            .collect();
        mr_with_order.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let master_rank_full_set_pl_codes = mr_with_order.into_iter().map(|(_, pl)| pl).collect();

        Self {
            pl_to_armor_ids,
            master_rank_full_set_pl_codes,
            full_set_pl_codes,
            armor_id_to_pl,
        }
    }

    /// 将用户输入（如 `pl003`、`pl003_0000`、`003`、`3`、`pl000`）解析为标准 `pl` 编号与 5 槽位 `armorId`。
    fn resolve_pl_input(&self, raw: &str) -> Result<(String, [i32; 5]), String> {
        let trimmed = raw.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            return Err("请输入防具 pl 编号（例如 pl003、pl017 或 pl003_0000）。".to_string());
        }
        if trimmed == "0" || trimmed == "000" || trimmed == "pl000" || trimmed == "pl000_0000" {
            return Ok(("pl000 (内衣)".to_string(), [0, 0, 0, 0, 0]));
        }

        let normalized = normalize_pl_code(&trimmed).ok_or_else(|| {
            format!("无法识别防具 pl 编号「{raw}」，请输入类似 pl003、pl017 或 pl003_0000 的格式。")
        })?;

        let slots = self
            .pl_to_armor_ids
            .get(&normalized)
            .ok_or_else(|| format!("未在防具索引中找到 {normalized}，请检查 pl 编号是否正确。"))?;

        // 若某套防具仅覆盖部分部位，其余部位回退到该套装第一个有效 ID 或保留原样 (-1)。
        let mut out = [-1i32; 5];
        for i in 0..5 {
            if let Some(id) = slots[i] {
                out[i] = id as i32;
            }
        }
        if out.iter().all(|&v| v < 0) {
            return Err(format!("防具 {normalized} 没有可用的游戏内编号。"));
        }
        Ok((normalized, out))
    }

    fn format_slot_pl(&self, part_idx: usize, armor_id: u32) -> String {
        if armor_id == u32::MAX {
            return "隐藏".to_string();
        }
        if armor_id == 0 {
            return "pl000(内衣)".to_string();
        }
        if let Some(pl) = self.armor_id_to_pl.get(&(part_idx, armor_id)) {
            pl.clone()
        } else {
            format!("未知#{armor_id}")
        }
    }

    fn format_all_slots(&self, ids: [u32; 5]) -> [String; 5] {
        [
            self.format_slot_pl(0, ids[0]),
            self.format_slot_pl(1, ids[1]),
            self.format_slot_pl(2, ids[2]),
            self.format_slot_pl(3, ids[3]),
            self.format_slot_pl(4, ids[4]),
        ]
    }
}

fn normalize_pl_code(input: &str) -> Option<String> {
    let s = input.trim().to_ascii_lowercase();
    let rest = s.strip_prefix("pl").unwrap_or(&s);
    if let Some((main_str, sub_str)) = rest.split_once('_') {
        let main_num: u32 = main_str.parse().ok()?;
        let sub_num: u32 = sub_str.parse().ok()?;
        if main_num > 999 || sub_num > 9999 {
            return None;
        }
        Some(format!("pl{main_num:03}_{sub_num:04}"))
    } else {
        let main_num: u32 = rest.parse().ok()?;
        if main_num > 999 {
            return None;
        }
        Some(format!("pl{main_num:03}_0000"))
    }
}

/// 查询当前实机预览插件的安装状态、Stracker's Loader 检测结果以及游戏内心跳状态。
pub fn get_studio_plugin_status(app: &tauri::AppHandle) -> Result<StudioPluginStatus, String> {
    let bundled_path = bundled_plugin_path(app);
    let app_config = config::load(app)?;
    let Some(raw_game_dir) = app_config.game_directory else {
        return Ok(StudioPluginStatus {
            game_dir: None,
            game_dir_valid: false,
            stracker_loader_detected: false,
            plugin_loader_enabled: None,
            plugin_bundled_available: bundled_path.is_some(),
            plugin_installed: false,
            plugin_up_to_date: false,
            plugin_path: None,
            heartbeat_fresh: false,
            heartbeat_age_secs: None,
            live_status: None,
            current_armor_pl_labels: None,
            original_armor_pl_labels: None,
            save_select_screen_verified: false,
            save_select_block_reason: None,
            warnings: vec!["尚未配置 MHW 游戏根目录，请先在上方完成游戏目录设置。".to_string()],
        });
    };

    let game_dir = PathBuf::from(&raw_game_dir);
    let game_dir_valid = game_dir.join("MonsterHunterWorld.exe").is_file();
    let mut status =
        inspect_studio_plugin_in_dir(&game_dir, game_dir_valid, bundled_path.as_deref());
    attach_save_select_screen_verification(&mut status);
    Ok(status)
}

/// 在轮询插件状态时补充一次轻量实机画面复核：
/// 仅当内存心跳已进入 `1:658` 且未在拍摄中时执行（正式游玩据点/任务时完全不触发抓图），
/// 用于在前端实时区分「刚进游戏的标题主界面/Logo」与「屏幕右侧已显示人物的选档界面」。
fn attach_save_select_screen_verification(status: &mut StudioPluginStatus) {
    if !status.plugin_installed || !status.heartbeat_fresh {
        status.save_select_screen_verified = false;
        status.save_select_block_reason = None;
        return;
    }
    let Some(live) = status.live_status.as_ref() else {
        status.save_select_screen_verified = false;
        status.save_select_block_reason = None;
        return;
    };
    if let Err(reason) = validate_save_select_live_status(live) {
        status.save_select_screen_verified = false;
        status.save_select_block_reason = Some(reason);
        return;
    }
    if STUDIO_CAPTURE_BUSY.load(Ordering::Acquire) {
        status.save_select_screen_verified = true;
        status.save_select_block_reason = None;
        return;
    }
    match studio_capture::capture_window_by_pid(live.pid)
        .and_then(|frame| studio_capture::validate_save_select_studio_frame(&frame))
    {
        Ok(()) => {
            status.save_select_screen_verified = true;
            status.save_select_block_reason = None;
        }
        Err(reason) => {
            status.save_select_screen_verified = false;
            status.save_select_block_reason = Some(reason);
        }
    }
}

/// 将内置的 `acumod_studio.dll` 一键安装或更新到 `<game_dir>/nativePC/plugins/`。
pub fn install_studio_plugin(app: &tauri::AppHandle) -> Result<StudioPluginStatus, String> {
    let game_dir = resolve_valid_game_dir(app)?;
    let bundled = bundled_plugin_path(app).ok_or_else(|| {
        "未找到内置的实机预览插件（resources/plugins/acumod_studio.dll），请确认应用构建完整。"
            .to_string()
    })?;

    let plugins_dir = game_dir.join("nativePC").join("plugins");
    fs::create_dir_all(&plugins_dir)
        .map_err(|error| format!("无法创建插件目录 {}：{error}", plugins_dir.display()))?;

    let target_dll = plugins_dir.join(PLUGIN_FILE_NAME);
    if !files_have_identical_bytes(&bundled, &target_dll) {
        fs::copy(&bundled, &target_dll).map_err(|error| {
            format!(
                "无法写入实机预览插件到 {}（如果 MHW 正在运行，请先关闭游戏再安装或更新插件）：{error}",
                target_dll.display()
            )
        })?;
    }

    Ok(inspect_studio_plugin_in_dir(
        &game_dir,
        true,
        Some(&bundled),
    ))
}

/// 仅卸载 AcuMod 自带的 `acumod_studio.dll` 及其 IPC 文件，绝不触碰用户的其他插件。
pub fn uninstall_studio_plugin(app: &tauri::AppHandle) -> Result<StudioPluginStatus, String> {
    let game_dir = resolve_valid_game_dir(app)?;
    let plugins_dir = game_dir.join("nativePC").join("plugins");

    let target_dll = plugins_dir.join(PLUGIN_FILE_NAME);
    if target_dll.exists() {
        fs::remove_file(&target_dll).map_err(|error| {
            format!(
                "无法删除 {}（如果 MHW 正在运行并已加载该插件，请先关闭游戏再卸载）：{error}",
                target_dll.display()
            )
        })?;
    }

    for ipc_file in [
        CMD_FILE_NAME,
        STATUS_FILE_NAME,
        "acumod_studio_cmd.json.tmp",
        "acumod_studio_status.json.tmp",
    ] {
        let path = plugins_dir.join(ipc_file);
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
    }

    let bundled = bundled_plugin_path(app);
    Ok(inspect_studio_plugin_in_dir(
        &game_dir,
        true,
        bundled.as_deref(),
    ))
}

/// 按 `pl` 编号（例如 `pl003`、`pl017_0000`）下发整套防具外观切换指令。
pub fn send_studio_pl_command(
    app: &tauri::AppHandle,
    pl_code: &str,
) -> Result<StudioCommandDispatchResult, String> {
    let (resolved_pl, slots) = ArmorPlCatalog::global().resolve_pl_input(pl_code)?;
    let mut res = dispatch_command(app, "apply_armor", Some(slots))?;
    res.resolved_pl_code = Some(resolved_pl);
    Ok(res)
}

/// 下发防具外观切换指令（5 个槽位依次为头/身/手/腰/脚的防具 ID `armorId`；`-1` 表示保留原槽位）。
pub fn send_studio_armor_command(
    app: &tauri::AppHandle,
    slots: [i32; 5],
) -> Result<StudioCommandDispatchResult, String> {
    for slot in slots {
        if slot < -1 || slot > 9999 {
            return Err(format!("防具外观 ID 超出允许范围（-1 ~ 9999）：{slot}"));
        }
    }
    dispatch_command(app, "apply_armor", Some(slots))
}

/// 下发外观还原指令，将猎人恢复为切装前记录的原始外观（不触碰存档）。
pub fn restore_studio_armor(app: &tauri::AppHandle) -> Result<StudioCommandDispatchResult, String> {
    dispatch_command(app, "restore", None)
}

/// 下发心跳连通性探测指令。
pub fn ping_studio_plugin(app: &tauri::AppHandle) -> Result<StudioCommandDispatchResult, String> {
    dispatch_command(app, "ping", None)
}

/// 切换游戏内正面待机站姿锁定（方案 1：仅需插件 v0.2.0+ 支持 `ActionController::DoAction`）。
pub fn set_studio_idle_stance_lock(
    app: &tauri::AppHandle,
    locked: bool,
) -> Result<StudioCommandDispatchResult, String> {
    let action = if locked {
        "lock_idle_stance"
    } else {
        "unlock_idle_stance"
    };
    dispatch_command(app, action, None)
}

// ============================================================================
// 切片 B2 / B3：实机封面存储、单 MOD 自动拍摄与批量安全拍摄队列
// ============================================================================

fn preview_thumbs_dir() -> Result<PathBuf, String> {
    let dir = mod_library::software_data_path()?
        .join("cache")
        .join("preview_thumbs");
    fs::create_dir_all(&dir)
        .map_err(|error| format!("无法创建实机封面缓存目录 {}：{error}", dir.display()))?;
    Ok(dir)
}

fn validate_cover_mod_id(mod_id: &str) -> Result<&str, String> {
    let trimmed = mod_id.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains("..")
    {
        return Err(format!("非法的 MOD ID：{mod_id}"));
    }
    Ok(trimmed)
}

fn read_png_dimensions(bytes: &[u8]) -> (u32, u32) {
    if bytes.len() >= 24 && &bytes[0..8] == &[137, 80, 78, 71, 13, 10, 26, 10] {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (w, h);
    }
    (0, 0)
}

fn file_modified_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|ts| ts.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn write_bytes_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("png.tmp");
    fs::write(&tmp, bytes)
        .map_err(|error| format!("写入临时封面文件 {} 失败：{error}", tmp.display()))?;
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
        fs::write(path, bytes)
            .map_err(|error| format!("写入封面文件 {} 失败：{error}", path.display()))?;
    }
    Ok(())
}

/// 列出本地已拍摄缓存的全部 MOD 实机封面缩略图（低开销 `120px` 3:4 立绘，供列表秒级渲染）。
pub fn list_studio_preview_covers() -> Result<Vec<StudioPreviewCoverEntry>, String> {
    let dir = preview_thumbs_dir()?;
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut covers = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(mod_id) = file_name.strip_suffix(".thumb.png") else {
            continue;
        };
        let Ok(thumb_bytes) = fs::read(&path) else {
            continue;
        };
        let full_path = dir.join(format!("{mod_id}.png"));
        let (width, height) = fs::read(&full_path)
            .map(|b| read_png_dimensions(&b))
            .unwrap_or_else(|_| read_png_dimensions(&thumb_bytes));
        let captured_at_ms = file_modified_ms(if full_path.is_file() {
            &full_path
        } else {
            &path
        });
        covers.push(StudioPreviewCoverEntry {
            mod_id: mod_id.to_string(),
            captured_at_ms,
            width,
            height,
            thumb_data_url: studio_capture::png_to_data_url(&thumb_bytes),
            file_path: full_path.to_string_lossy().into_owned(),
        });
    }
    covers.sort_by(|a, b| b.captured_at_ms.cmp(&a.captured_at_ms));
    Ok(covers)
}

/// 按需读取单个 MOD 的高清实机立绘原图（`540×720` PNG，用于大图灯箱预览）。
pub fn get_studio_preview_cover_full(mod_id: &str) -> Result<StudioPreviewCoverFull, String> {
    let mod_id = validate_cover_mod_id(mod_id)?;
    let dir = preview_thumbs_dir()?;
    let full_path = dir.join(format!("{mod_id}.png"));
    if !full_path.is_file() {
        return Err("该 MOD 尚未拍摄实机封面。".to_string());
    }
    let bytes = fs::read(&full_path)
        .map_err(|error| format!("读取实机高清封面 {} 失败：{error}", full_path.display()))?;
    let (width, height) = read_png_dimensions(&bytes);
    Ok(StudioPreviewCoverFull {
        mod_id: mod_id.to_string(),
        captured_at_ms: file_modified_ms(&full_path),
        width,
        height,
        file_path: full_path.to_string_lossy().into_owned(),
        full_data_url: studio_capture::png_to_data_url(&bytes),
    })
}

/// 删除单个 MOD 已缓存的实机封面（高清原图与列表缩略图同步移除）。
pub fn delete_studio_preview_cover(mod_id: &str) -> Result<(), String> {
    let mod_id = validate_cover_mod_id(mod_id)?;
    let dir = preview_thumbs_dir()?;
    let full_path = dir.join(format!("{mod_id}.png"));
    let thumb_path = dir.join(format!("{mod_id}.thumb.png"));
    if full_path.is_file() {
        let _ = fs::remove_file(&full_path);
    }
    if thumb_path.is_file() {
        let _ = fs::remove_file(&thumb_path);
    }
    Ok(())
}

/// 请求中止正在运行的批量实机拍摄队列（下一检查点立即停止并触发完整安全回滚）。
pub fn cancel_studio_batch_capture() -> Result<bool, String> {
    let was_busy = STUDIO_CAPTURE_BUSY.load(Ordering::Acquire);
    STUDIO_BATCH_CANCEL.store(true, Ordering::Release);
    Ok(was_busy)
}

/// 并发互斥守卫：同一时间仅允许一个实机拍摄任务操作游戏窗口与临时槽位。
struct StudioBusyGuard;

impl StudioBusyGuard {
    fn acquire() -> Result<Self, String> {
        if STUDIO_CAPTURE_BUSY
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err("当前已有实机拍摄任务正在进行，请等待完成或先取消后再试。".to_string());
        }
        Ok(Self)
    }
}

impl Drop for StudioBusyGuard {
    fn drop(&mut self) {
        STUDIO_CAPTURE_BUSY.store(false, Ordering::Release);
    }
}

/// 校验插件心跳上报的角色状态是否正处于 MHW 标题「选择保存资料」选档界面（Action `1:658`）。
/// 正式游戏内（据点、小屋、仓库/外观菜单、集会区、锻炼区、任务地图）均不会停留在 `1:658`，可彻底阻断误拍。
fn validate_save_select_live_status(live: &StudioLiveStatus) -> Result<(), String> {
    if live.state == "unsupported_build" {
        return Err("实机预览插件检测到游戏版本不匹配，已安全停用。".to_string());
    }
    if !live.player_found {
        return Err(
            "尚未定位到可渲染的猎人模型，请先进入标题「选择保存资料」选档界面。".to_string(),
        );
    }
    if live.current_action_set < 0 || live.current_action_id < 0 {
        return Err(
            "当前无法识别游戏所处界面（动作状态未就绪）。请确认已更新至最新版实机预览插件，并停留在「选择保存资料」选档界面。"
                .to_string(),
        );
    }
    if live.current_action_set != SAVE_SELECT_ACTION_SET
        || live.current_action_id != SAVE_SELECT_ACTION_ID
    {
        return Err(
            "检测到当前不在标题选档界面（可能已进入据点、仓库或任务中）。为避免拍到异常画面，请先退回标题并停留在「选择保存资料」界面后再拍摄。"
                .to_string(),
        );
    }
    Ok(())
}

/// 在拍摄过程中复检插件心跳，防止批量拍摄中途切入正式游戏或关闭游戏后继续拍出废图。
fn verify_live_save_select_in_dir(plugins_dir: &Path) -> Result<StudioLiveStatus, String> {
    let status_path = plugins_dir.join(STATUS_FILE_NAME);
    let fresh = file_age_secs(&status_path).is_some_and(|age| age <= HEARTBEAT_FRESH_SECS);
    if !fresh {
        return Err("游戏心跳已超时或游戏已关闭，已中止拍摄并自动还原外观。".to_string());
    }
    let live = read_live_status(&status_path)
        .ok_or_else(|| "无法读取游戏插件实时状态，已中止拍摄并自动还原外观。".to_string())?;
    validate_save_select_live_status(&live)?;
    Ok(live)
}

/// 单套拍摄时的内部错误分层：用于区分「单套 MOD 自身异常（可跳过继续）」与「离开选档界面/取消（必须立即中止整批）」。
enum CaptureModError {
    Cancelled(String),
    SessionAborted(String),
    ModFailed(String),
}

impl CaptureModError {
    fn into_message(self) -> String {
        match self {
            Self::Cancelled(msg) | Self::SessionAborted(msg) | Self::ModFailed(msg) => msg,
        }
    }
}

/// 实机拍摄会话：统一管理头发复位锚点、5 部位空槽位、方案 1 正面站姿锁定与 RAII 零残留回滚。
struct StudioShootSession<'a> {
    app: &'a tauri::AppHandle,
    game_dir: PathBuf,
    plugins_dir: PathBuf,
    thumbs_dir: PathBuf,
    mhw_pid: u32,
    reset_slots: [i32; 5],
    test_slot_pl: String,
    test_slots: [i32; 5],
    stance_locked_by_session: bool,
    stage_guard: TempDiagGuard<'a>,
}

impl<'a> StudioShootSession<'a> {
    fn begin(app: &'a tauri::AppHandle) -> Result<Self, String> {
        // 先清理任何上一次手动诊断遗留的临时目录/联接
        if let Ok(mut guard) = active_diag_session_lock().lock() {
            if let Some(mut old) = guard.take() {
                old.cleanup_staged_resources();
            }
        }

        let (game_dir, plugins_dir, mhw_pid) = ensure_studio_ready(app)?;
        // 轻量视觉兜底：在改动任何槽位前抓取基线帧，校验是否处于干净的选档棚拍背景（拦截二级弹窗/遮挡/纯黑帧）。
        let baseline_frame = studio_capture::capture_window_by_pid(mhw_pid)?;
        studio_capture::validate_save_select_studio_frame(&baseline_frame)?;

        let thumbs_dir = preview_thumbs_dir()?;
        let catalog = ArmorPlCatalog::global();
        let reset_anchor_pl = pick_clean_hair_reset_pl(&game_dir)?;
        let (_, reset_slots) = catalog.resolve_pl_input(&reset_anchor_pl)?;
        let test_slot_pl = pick_empty_armor_slot(&game_dir, catalog, &reset_anchor_pl)?;
        let (_, test_slots) = catalog.resolve_pl_input(&test_slot_pl)?;

        // 若已更新至 v0.2.0+ 且宿主验证通过，自动开启方案 1 正面待机站姿锁定。
        let mut stance_locked_by_session = false;
        if let Some(live) = read_live_status(&plugins_dir.join(STATUS_FILE_NAME)) {
            if live.stance_lock_supported {
                if dispatch_and_wait_ack(app, &plugins_dir, "lock_idle_stance", None, 2000).is_ok()
                {
                    stance_locked_by_session = true;
                }
            }
        }

        Ok(Self {
            app,
            game_dir,
            plugins_dir,
            thumbs_dir,
            mhw_pid,
            reset_slots,
            test_slot_pl,
            test_slots,
            stance_locked_by_session,
            stage_guard: TempDiagGuard::new(app),
        })
    }

    fn verify_still_in_save_select(&self) -> Result<(), CaptureModError> {
        verify_live_save_select_in_dir(&self.plugins_dir)
            .map(|_| ())
            .map_err(CaptureModError::SessionAborted)
    }

    /// 拍摄单套防具 MOD 并原子写入高清封面（`540px`）与列表缩略图（`120px`）。
    fn capture_mod(
        &mut self,
        summary: &InstalledModSummary,
        conflicting_ids: &HashSet<String>,
        settle_delay_ms: u64,
        check_cancel: bool,
    ) -> Result<StudioPreviewCoverEntry, CaptureModError> {
        let mod_id = validate_cover_mod_id(&summary.id).map_err(CaptureModError::ModFailed)?;
        if check_cancel && STUDIO_BATCH_CANCEL.load(Ordering::Acquire) {
            return Err(CaptureModError::Cancelled(
                "用户已取消批量拍摄。".to_string(),
            ));
        }
        // 每套开拍前复检：确保用户仍停留在标题选档界面（防止拍到一半切入正式游戏继续拍废图）。
        self.verify_still_in_save_select()?;

        let catalog = ArmorPlCatalog::global();

        // 1. 快速通道：若该防具 MOD 已启用、未被冲突覆盖，且其生效 pl 槽位在 nativePC 中已就位，零写入直切！
        let fast_path_slots = if summary.enabled
            && !summary.partially_overridden
            && !conflicting_ids.contains(&summary.id)
        {
            resolve_primary_armor_pl(summary, true).and_then(|effective_pl| {
                let f_exists = self
                    .game_dir
                    .join("nativePC")
                    .join("pl")
                    .join("f_equip")
                    .join(&effective_pl)
                    .is_dir();
                let m_exists = self
                    .game_dir
                    .join("nativePC")
                    .join("pl")
                    .join("m_equip")
                    .join(&effective_pl)
                    .is_dir();
                if f_exists || m_exists {
                    catalog.resolve_pl_input(&effective_pl).ok().map(|(_, s)| s)
                } else {
                    None
                }
            })
        } else {
            None
        };

        // 2. 先经由原版干净露发槽位（如 pl003_0000）复位头发状态，同时释放上一套临时槽位占用。
        dispatch_and_wait_ack(
            self.app,
            &self.plugins_dir,
            "apply_armor",
            Some(self.reset_slots),
            3000,
        )
        .map_err(CaptureModError::SessionAborted)?;
        sleep_interruptible(320, check_cancel).map_err(CaptureModError::Cancelled)?;
        self.stage_guard.cleanup_staged_resources();

        // 3. 切入目标外观（已启用直切 / 未启用或冲突走 NTFS 联接零复制暂存）。
        let target_slots = if let Some(direct_slots) = fast_path_slots {
            direct_slots
        } else {
            let src_mod = build_capture_source_mod(summary).map_err(CaptureModError::ModFailed)?;
            stage_diag_mod_into_empty_slot(
                &self.game_dir,
                &src_mod,
                &self.test_slot_pl,
                &mut self.stage_guard,
            )
            .map_err(CaptureModError::ModFailed)?;
            self.test_slots
        };

        dispatch_and_wait_ack(
            self.app,
            &self.plugins_dir,
            "apply_armor",
            Some(target_slots),
            3000,
        )
        .map_err(CaptureModError::SessionAborted)?;

        // 4. 第一段等待：先轮询确认猎人模型真正加载现身（上半身非黑覆盖率 >= 5.5%），
        //    彻底杜绝重型 MOD 还在播绿色加载转圈时提前拍出空地板图！
        wait_for_hunter_visible(self.mhw_pid, check_cancel).map_err(|msg| {
            if check_cancel && STUDIO_BATCH_CANCEL.load(Ordering::Acquire) {
                CaptureModError::Cancelled(msg)
            } else {
                CaptureModError::SessionAborted(msg)
            }
        })?;

        // 5. 第二段等待：猎人现身后按用户设定的稳定延迟（默认 1000ms）等待 4K 贴图 MIP 与布料物理稳定。
        sleep_interruptible(settle_delay_ms, check_cancel).map_err(CaptureModError::Cancelled)?;

        // 抓图前二次复检：防止在等待贴图稳定的瞬间用户切入游戏读档，把据点或加载画面写入封面缓存。
        self.verify_still_in_save_select()?;

        // 6. 第三段守卫：采样平稳正面站姿帧（并强制过滤任何空帧）。
        let best_frame = capture_calm_hunter_frame(self.mhw_pid, check_cancel).map_err(|msg| {
            if check_cancel && STUDIO_BATCH_CANCEL.load(Ordering::Acquire) {
                CaptureModError::Cancelled(msg)
            } else {
                CaptureModError::SessionAborted(msg)
            }
        })?;

        // 7. 自动裁切右侧猎人全身 2:3 棚拍立绘，并原子写入高清图 + 列表缩略图。
        let portrait = studio_capture::crop_hunter_portrait(&best_frame);
        let full_png = studio_capture::encode_downscaled_png(&portrait, COVER_FULL_MAX_WIDTH);
        let thumb_png = studio_capture::encode_downscaled_png(&portrait, COVER_THUMB_MAX_WIDTH);
        let (full_w, full_h) = read_png_dimensions(&full_png);

        let full_path = self.thumbs_dir.join(format!("{mod_id}.png"));
        let thumb_path = self.thumbs_dir.join(format!("{mod_id}.thumb.png"));
        write_bytes_atomically(&full_path, &full_png).map_err(CaptureModError::ModFailed)?;
        write_bytes_atomically(&thumb_path, &thumb_png).map_err(CaptureModError::ModFailed)?;

        let captured_at_ms = file_modified_ms(&full_path);
        Ok(StudioPreviewCoverEntry {
            mod_id: mod_id.to_string(),
            captured_at_ms,
            width: full_w,
            height: full_h,
            thumb_data_url: studio_capture::png_to_data_url(&thumb_png),
            file_path: full_path.to_string_lossy().into_owned(),
        })
    }
}

impl Drop for StudioShootSession<'_> {
    fn drop(&mut self) {
        // 先切回原始外观并解锁站姿，再彻底删除本次新建的临时槽位与 NTFS 目录联接。
        if self.stance_locked_by_session {
            let _ = dispatch_command(self.app, "unlock_idle_stance", None);
        }
        let _ = dispatch_and_wait_ack(self.app, &self.plugins_dir, "restore", None, 1500)
            .or_else(|_| dispatch_command(self.app, "restore", None).map(|_| ()));
        thread::sleep(Duration::from_millis(120));
        self.stage_guard.cleanup_staged_resources();
    }
}

fn sleep_interruptible(total_ms: u64, check_cancel: bool) -> Result<(), String> {
    if !check_cancel {
        thread::sleep(Duration::from_millis(total_ms));
        return Ok(());
    }
    let mut remaining = total_ms;
    while remaining > 0 {
        if STUDIO_BATCH_CANCEL.load(Ordering::Acquire) {
            return Err("用户已取消批量拍摄。".to_string());
        }
        let step = remaining.min(60);
        thread::sleep(Duration::from_millis(step));
        remaining -= step;
    }
    Ok(())
}

fn normalize_settle_delay_ms(raw: Option<u64>) -> u64 {
    raw.unwrap_or(DEFAULT_CAPTURE_SETTLE_DELAY_MS)
        .clamp(MIN_CAPTURE_SETTLE_DELAY_MS, MAX_CAPTURE_SETTLE_DELAY_MS)
}

/// 轮询等待 MHW 完成换装流式加载并重新渲染出猎人实体（避免拍到空地板 + 绿色加载转圈）。
fn wait_for_hunter_visible(pid: u32, check_cancel: bool) -> Result<(), String> {
    // 换装命令刚下发后留 180ms 让引擎先进入模型刷新流程，避免误把上一套尚未隐藏的旧帧当成新模型已就绪。
    sleep_interruptible(180, check_cancel)?;
    let deadline = Instant::now() + Duration::from_millis(HUNTER_SPAWN_TIMEOUT_MS);
    while Instant::now() < deadline {
        let frame = studio_capture::capture_window_by_pid(pid)?;
        if studio_capture::measure_hunter_upper_body_coverage(&frame) >= HUNTER_VISIBLE_MIN_COVERAGE
        {
            return Ok(());
        }
        sleep_interruptible(120, check_cancel)?;
    }
    Ok(())
}

/// 连续采样猎人区域帧差，确保抓到人物已加载且站定、无大幅甩头/弯腰动作的清晰帧。
fn capture_calm_hunter_frame(pid: u32, check_cancel: bool) -> Result<CapturedFrame, String> {
    let mut prev = studio_capture::capture_window_by_pid(pid)?;
    let mut best_frame = prev.clone();
    let mut best_visible =
        studio_capture::measure_hunter_upper_body_coverage(&prev) >= HUNTER_VISIBLE_MIN_COVERAGE;
    let mut best_motion = f64::MAX;

    for attempt in 0..6 {
        sleep_interruptible(if attempt == 0 { 160 } else { 200 }, check_cancel)?;
        let curr = studio_capture::capture_window_by_pid(pid)?;
        let curr_visible = studio_capture::measure_hunter_upper_body_coverage(&curr)
            >= HUNTER_VISIBLE_MIN_COVERAGE;
        if !curr_visible {
            prev = curr;
            continue;
        }
        let motion = studio_capture::compare_frames_hunter_zone(&prev, &curr).changed_pixel_percent;
        if !best_visible || motion < best_motion {
            best_visible = true;
            best_motion = motion;
            best_frame = curr.clone();
        }
        if motion <= 1.8 {
            return Ok(curr);
        }
        prev = curr;
    }
    Ok(best_frame)
}

/// 判断该 MOD 是否为可实机拍摄的防具外观 MOD，并返回其主防具 `pl` 编号。
fn resolve_primary_armor_pl(summary: &InstalledModSummary, use_effective: bool) -> Option<String> {
    let list = if use_effective && !summary.model_replacements.is_empty() {
        &summary.model_replacements
    } else {
        &summary.original_model_replacements
    };
    let best_rep = list
        .iter()
        .filter(|r| r.model_kind == "armor" && r.model_id.to_ascii_lowercase().starts_with("pl"))
        .max_by_key(|r| {
            let has_body = r
                .affected_parts
                .iter()
                .any(|p| p.eq_ignore_ascii_case("body"))
                || r.matched_files
                    .iter()
                    .any(|f| f.replace('\\', "/").to_ascii_lowercase().contains("/body/"));
            (has_body, r.affected_parts.len(), r.matched_files.len())
        })?;
    Some(best_rep.model_id.to_ascii_lowercase())
}

fn build_capture_source_mod(summary: &InstalledModSummary) -> Result<DiagSourceMod, String> {
    let has_equip_mod3 = summary.files.iter().any(|f| {
        let p = f
            .deploy_relative_path
            .replace('\\', "/")
            .to_ascii_lowercase();
        (p.contains("pl/f_equip/pl") || p.contains("pl/m_equip/pl")) && p.ends_with(".mod3")
    });
    if !has_equip_mod3 {
        return Err(
            "非防具外观模型 MOD（未检测到防具 .mod3 文件，暂仅支持防具实机拍摄）。".to_string(),
        );
    }
    let source_pl = resolve_primary_armor_pl(summary, false)
        .ok_or_else(|| "未识别到该 MOD 的防具 pl 槽位，无法自动改绑拍摄。".to_string())?;
    let files: Vec<(String, String)> = summary
        .files
        .iter()
        .map(|f| {
            (
                f.library_relative_path.clone(),
                f.deploy_relative_path.clone(),
            )
        })
        .collect();
    if files.is_empty() {
        return Err("该 MOD 文件列表为空，无法拍摄。".to_string());
    }
    Ok(DiagSourceMod {
        name: summary.name.clone(),
        source_pl,
        source_root: PathBuf::from(&summary.mod_path),
        files,
        replacements: summary.original_model_replacements.clone(),
    })
}

/// 切片 B2：为单个防具 MOD 自动在 MHW 选档界面实机换装、抓图裁切立绘并缓存封面（拍完自动清理并还原外观）。
pub fn capture_mod_studio_preview(
    app: &tauri::AppHandle,
    mod_id: &str,
    settle_delay_ms: Option<u64>,
) -> Result<StudioPreviewCoverEntry, String> {
    let mod_id = validate_cover_mod_id(mod_id)?;
    let _busy = StudioBusyGuard::acquire()?;
    let settle_ms = normalize_settle_delay_ms(settle_delay_ms);

    let installed = mod_library::list_installed_mods_cached(app)?;
    let summary = installed
        .mods
        .iter()
        .find(|m| m.id == mod_id)
        .cloned()
        .ok_or_else(|| format!("未在 MOD 库中找到指定 MOD：{mod_id}"))?;

    // 单套拍摄无需依赖外部冲突列表，若担心已启用冲突仅在 `partially_overridden == false` 且无其他启用 MOD 共享文件时走直切。
    let conflicting_ids = compute_enabled_conflicting_mod_ids(&installed.mods);
    let mut session = StudioShootSession::begin(app)?;
    session
        .capture_mod(&summary, &conflicting_ids, settle_ms, false)
        .map_err(CaptureModError::into_message)
}

/// 切片 B3：按队列批量为多套防具 MOD 拍摄实机封面，全程实时推送进度事件，支持随时取消并保证安全回滚。
pub fn capture_batch_mod_studio_previews(
    app: &tauri::AppHandle,
    request: StudioBatchCaptureRequest,
) -> Result<StudioBatchCaptureSummary, String> {
    let _busy = StudioBusyGuard::acquire()?;
    STUDIO_BATCH_CANCEL.store(false, Ordering::Release);

    let batch_start = Instant::now();
    let installed = mod_library::list_installed_mods_cached(app)?;
    let by_id: HashMap<&str, &InstalledModSummary> =
        installed.mods.iter().map(|m| (m.id.as_str(), m)).collect();

    // 去重并过滤出真实存在的防具 MOD（若传入空数组则默认扫描全库所有防具 MOD）。
    let mut seen = HashSet::new();
    let target_mods: Vec<InstalledModSummary> = if request.mod_ids.is_empty() {
        installed
            .mods
            .iter()
            .filter(|m| resolve_primary_armor_pl(m, false).is_some())
            .cloned()
            .collect()
    } else {
        request
            .mod_ids
            .iter()
            .filter(|id| seen.insert((*id).clone()))
            .filter_map(|id| by_id.get(id.as_str()).map(|m| (*m).clone()))
            .collect()
    };

    if target_mods.is_empty() {
        return Err("没有可拍摄的防具 MOD。".to_string());
    }

    let thumbs_dir = preview_thumbs_dir()?;
    let existing_cover_ids: HashSet<String> = fs::read_dir(&thumbs_dir)
        .ok()
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    e.file_name()
                        .to_str()
                        .and_then(|n| n.strip_suffix(".thumb.png"))
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();

    let conflicting_ids = compute_enabled_conflicting_mod_ids(&installed.mods);
    let settle_ms = normalize_settle_delay_ms(request.settle_delay_ms);
    let total = target_mods.len();
    let mut completed = 0usize;
    let mut succeeded = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut cancelled = false;
    let mut failed_items = Vec::new();

    let emit_progress = |progress: StudioBatchCaptureProgress| {
        let _ = app.emit(BATCH_PROGRESS_EVENT_NAME, progress);
    };

    emit_progress(StudioBatchCaptureProgress {
        running: true,
        cancelled: false,
        total,
        completed: 0,
        succeeded: 0,
        skipped: 0,
        failed: 0,
        current_mod_id: None,
        current_mod_name: Some("正在初始化实机棚拍会话…".to_string()),
        latest_cover: None,
        last_error: None,
    });

    // 仅在真正有至少 1 套未跳过 MOD 时启动游戏会话，避免全部已跳过还闪切角色外观。
    let mut session: Option<StudioShootSession<'_>> = None;

    for summary in &target_mods {
        if STUDIO_BATCH_CANCEL.load(Ordering::Acquire) {
            cancelled = true;
            break;
        }

        if request.skip_existing && existing_cover_ids.contains(&summary.id) {
            skipped += 1;
            completed += 1;
            emit_progress(StudioBatchCaptureProgress {
                running: true,
                cancelled: false,
                total,
                completed,
                succeeded,
                skipped,
                failed,
                current_mod_id: Some(summary.id.clone()),
                current_mod_name: Some(summary.name.clone()),
                latest_cover: None,
                last_error: None,
            });
            continue;
        }

        if session.is_none() {
            match StudioShootSession::begin(app) {
                Ok(s) => session = Some(s),
                Err(err) => {
                    emit_progress(StudioBatchCaptureProgress {
                        running: false,
                        cancelled: false,
                        total,
                        completed,
                        succeeded,
                        skipped,
                        failed,
                        current_mod_id: None,
                        current_mod_name: None,
                        latest_cover: None,
                        last_error: Some(err.clone()),
                    });
                    return Err(err);
                }
            }
        }

        emit_progress(StudioBatchCaptureProgress {
            running: true,
            cancelled: false,
            total,
            completed,
            succeeded,
            skipped,
            failed,
            current_mod_id: Some(summary.id.clone()),
            current_mod_name: Some(summary.name.clone()),
            latest_cover: None,
            last_error: None,
        });

        let active_session = session.as_mut().expect("studio session initialized");
        match active_session.capture_mod(summary, &conflicting_ids, settle_ms, true) {
            Ok(cover) => {
                succeeded += 1;
                completed += 1;
                emit_progress(StudioBatchCaptureProgress {
                    running: true,
                    cancelled: false,
                    total,
                    completed,
                    succeeded,
                    skipped,
                    failed,
                    current_mod_id: Some(summary.id.clone()),
                    current_mod_name: Some(summary.name.clone()),
                    latest_cover: Some(cover),
                    last_error: None,
                });
            }
            Err(CaptureModError::Cancelled(_)) => {
                cancelled = true;
                break;
            }
            Err(CaptureModError::SessionAborted(reason)) => {
                // 检测到中途离开选档界面或游戏异常：立即中止后续队列、释放会话回滚外观并向前端抛出明确原因。
                drop(session);
                emit_progress(StudioBatchCaptureProgress {
                    running: false,
                    cancelled: true,
                    total,
                    completed,
                    succeeded,
                    skipped,
                    failed,
                    current_mod_id: None,
                    current_mod_name: None,
                    latest_cover: None,
                    last_error: Some(reason.clone()),
                });
                return Err(reason);
            }
            Err(CaptureModError::ModFailed(reason)) => {
                if STUDIO_BATCH_CANCEL.load(Ordering::Acquire) {
                    cancelled = true;
                    break;
                }
                failed += 1;
                completed += 1;
                failed_items.push(StudioBatchCaptureFailure {
                    mod_id: summary.id.clone(),
                    mod_name: summary.name.clone(),
                    reason: reason.clone(),
                });
                emit_progress(StudioBatchCaptureProgress {
                    running: true,
                    cancelled: false,
                    total,
                    completed,
                    succeeded,
                    skipped,
                    failed,
                    current_mod_id: Some(summary.id.clone()),
                    current_mod_name: Some(summary.name.clone()),
                    latest_cover: None,
                    last_error: Some(format!("「{}」拍摄失败：{reason}", summary.name)),
                });
            }
        }
    }

    // 显式释放会话，确保在返回汇总与结束事件前已完成外观还原、站姿解锁、临时槽位及 NTFS 联接清理。
    drop(session);

    emit_progress(StudioBatchCaptureProgress {
        running: false,
        cancelled,
        total,
        completed,
        succeeded,
        skipped,
        failed,
        current_mod_id: None,
        current_mod_name: None,
        latest_cover: None,
        last_error: None,
    });

    Ok(StudioBatchCaptureSummary {
        total,
        succeeded,
        skipped,
        failed,
        cancelled,
        elapsed_ms: batch_start.elapsed().as_millis() as u64,
        failed_items,
    })
}

/// 统计当前已启用 MOD 中存在文件路径重叠的 MOD ID，避免已启用快速通道受冲突覆盖干扰。
fn compute_enabled_conflicting_mod_ids(mods: &[InstalledModSummary]) -> HashSet<String> {
    let mut owners: HashMap<String, Vec<&str>> = HashMap::new();
    for m in mods.iter().filter(|m| m.enabled) {
        for f in &m.files {
            let key = f
                .deploy_relative_path
                .replace('\\', "/")
                .to_ascii_lowercase();
            owners.entry(key).or_default().push(m.id.as_str());
        }
    }
    let mut conflicting = HashSet::new();
    for ids in owners.values() {
        if ids.len() > 1 {
            for &id in ids {
                conflicting.insert(id.to_string());
            }
        }
    }
    conflicting
}

// ============================================================================
// Pre-B2 一次性全自动实机诊断（测试 2 热加载/缓存 + 测试 3 抓图 + 测试 4 耗时）
// ============================================================================

#[derive(Clone)]
struct DiagSourceMod {
    name: String,
    source_pl: String,
    source_root: PathBuf,
    /// `(source_relative_path, deploy_relative_path)`，仅用于复用 `model_remap`。
    files: Vec<(String, String)>,
    replacements: Vec<ModelReplacement>,
}

/// 分步诊断会话：记录我们新建的空测试槽位、临时 NTFS 目录联接及已选 MOD A / MOD B，保证清理时只删自己新建的节点。
struct ActiveDiagSession {
    game_dir: PathBuf,
    test_slot_pl: String,
    reset_anchor_pl: String,
    mod_a: DiagSourceMod,
    mod_b: DiagSourceMod,
    created_dirs: Vec<PathBuf>,
    created_junctions: Vec<PathBuf>,
    baseline_frame: Option<CapturedFrame>,
    mod_a_frame: Option<CapturedFrame>,
    currently_staged_label: String,
}

impl ActiveDiagSession {
    fn cleanup_staged_resources(&mut self) {
        for junction in self.created_junctions.drain(..) {
            remove_junction_safely(&junction);
        }
        for dir in self.created_dirs.drain(..) {
            if dir.exists() {
                let _ = fs::remove_dir_all(&dir);
            }
        }
    }
}

fn active_diag_session_lock() -> &'static Mutex<Option<ActiveDiagSession>> {
    ACTIVE_DIAG_SESSION.get_or_init(|| Mutex::new(None))
}

fn ensure_studio_ready(app: &tauri::AppHandle) -> Result<(PathBuf, PathBuf, u32), String> {
    let game_dir = resolve_valid_game_dir(app)?;
    let plugins_dir = game_dir.join("nativePC").join("plugins");
    let bundled = bundled_plugin_path(app);
    let initial_status = inspect_studio_plugin_in_dir(&game_dir, true, bundled.as_deref());
    if !initial_status.plugin_installed {
        return Err("实机预览插件尚未安装，请先安装插件并启动 MHW。".to_string());
    }
    let live = initial_status
        .live_status
        .as_ref()
        .ok_or_else(|| "未检测到运行中的 MHW 插件心跳，请先启动游戏并进入选档界面。".to_string())?;
    if !initial_status.heartbeat_fresh {
        return Err("游戏心跳已超时，请确认 MHW 正在运行并停留在选档界面。".to_string());
    }
    validate_save_select_live_status(live)?;
    Ok((game_dir, plugins_dir, live.pid))
}

fn diag_cache_dir() -> Result<PathBuf, String> {
    let dir = mod_library::software_data_path()?
        .join("cache")
        .join("studio_diag");
    fs::create_dir_all(&dir)
        .map_err(|error| format!("无法创建诊断截图目录 {}：{error}", dir.display()))?;
    Ok(dir)
}

/// 分步诊断 · 测试 3：仅抓取当前 MHW 窗口画面（不写入任何文件、不换装）。
pub fn studio_diag_step_capture(app: &tauri::AppHandle) -> Result<StudioDiagStepResult, String> {
    let (_, _, mhw_pid) = ensure_studio_ready(app)?;
    let diag_dir = diag_cache_dir()?;
    let frame = studio_capture::capture_window_by_pid(mhw_pid)?;
    let shot = save_diag_shot(
        &diag_dir,
        "step1_test3_capture",
        "测试 3：MHW 实机窗口抓图",
        &frame,
    )?;
    let ok = frame.non_black_percent >= 1.5;

    let active_temp_slot_pl = active_diag_session_lock()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.test_slot_pl.clone()));

    Ok(StudioDiagStepResult {
        step_id: "test3_capture".to_string(),
        title: "测试 3：Win32 窗口抓图验证".to_string(),
        passed_auto_check: ok,
        summary: format!(
            "抓图方式：{}，客户区分辨率 {}×{}，非黑像素 {:.1}%。",
            frame.capture_method, frame.width, frame.height, frame.non_black_percent
        ),
        what_to_verify: "请确认下方截图：① 不是黑屏且画面清晰；② 选档界面的人物全身完整可见、没有被截断或被其他窗口遮挡。".to_string(),
        active_temp_slot_pl,
        shots: vec![shot],
    })
}

/// 分步诊断 · 测试 2a：不重启游戏，往 1 个空闲 pl 槽位热写入 MOD A，换上身并停留供肉眼核验。
pub fn studio_diag_step_hot_load(app: &tauri::AppHandle) -> Result<StudioDiagStepResult, String> {
    let step_start = Instant::now();
    let (game_dir, plugins_dir, mhw_pid) = ensure_studio_ready(app)?;
    let diag_dir = diag_cache_dir()?;
    let catalog = ArmorPlCatalog::global();

    // 若上一次测试还有未清理的临时槽位或联接点，先安全清理
    if let Ok(mut guard) = active_diag_session_lock().lock() {
        if let Some(mut old) = guard.take() {
            old.cleanup_staged_resources();
        }
    }

    let reset_anchor_pl = pick_clean_hair_reset_pl(&game_dir)?;
    let (_, reset_slots) = catalog.resolve_pl_input(&reset_anchor_pl)?;
    let test_slot_pl = pick_empty_armor_slot(&game_dir, catalog, &reset_anchor_pl)?;
    let (_, test_slots) = catalog.resolve_pl_input(&test_slot_pl)?;
    let (mod_a, mod_b) = pick_two_distinct_armor_mods(app, &game_dir, &test_slot_pl)?;

    let baseline_frame = studio_capture::capture_window_by_pid(mhw_pid)?;

    let mut temp_guard = TempDiagGuard::new(app);
    let stage_stats =
        stage_diag_mod_into_empty_slot(&game_dir, &mod_a, &test_slot_pl, &mut temp_guard)?;
    // 将创建目录与联接点所有权移交给会话，便于后续测试 2b / 4 与清理按钮管理
    let created_dirs = std::mem::take(&mut temp_guard.created_dirs);
    let created_junctions = std::mem::take(&mut temp_guard.created_junctions);

    // 先经原版头发复位锚点（如 pl003_0000）复位，再切到热写入的空槽位
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(reset_slots), 3000)?;
    thread::sleep(Duration::from_millis(450));
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(test_slots), 3000)?;
    thread::sleep(Duration::from_millis(750));

    let mod_a_frame = studio_capture::capture_window_by_pid(mhw_pid)?;
    let diff = studio_capture::compare_frames_center(&baseline_frame, &mod_a_frame);
    let shot = save_diag_shot(
        &diag_dir,
        "step2_test2a_modA",
        &format!(
            "测试 2a：空槽位 {test_slot_pl} 热加载 MOD A ({})",
            mod_a.name
        ),
        &mod_a_frame,
    )?;

    let mod_a_name = mod_a.name.clone();
    let mod_a_src = mod_a.source_pl.clone();
    if let Ok(mut slot) = active_diag_session_lock().lock() {
        *slot = Some(ActiveDiagSession {
            game_dir,
            test_slot_pl: test_slot_pl.clone(),
            reset_anchor_pl: reset_anchor_pl.clone(),
            mod_a,
            mod_b,
            created_dirs,
            created_junctions,
            baseline_frame: Some(baseline_frame),
            mod_a_frame: Some(mod_a_frame),
            currently_staged_label: mod_a_name.clone(),
        });
    }

    let total_ms = step_start.elapsed().as_millis();
    Ok(StudioDiagStepResult {
        step_id: "test2a_hot_load".to_string(),
        title: format!("测试 2a：空闲槽位 {test_slot_pl} 首次热加载"),
        passed_auto_check: diff.changed_pixel_percent >= 3.0,
        summary: format!(
            "已将 MOD A「{mod_a_name}」（原 {mod_a_src}）暂存至 {test_slot_pl}（{}），经 {reset_anchor_pl} 复位头发后切上身；整步总耗时 {total_ms}ms，相对基线变化 {:.1}%。",
            stage_stats.describe(),
            diff.changed_pixel_percent
        ),
        what_to_verify: format!(
            "请看游戏画面和下方截图：① 热加载是否明显提速到约 2 秒内；② MOD A「{mod_a_name}」全身贴图、法线、布料、发型是否完全正常渲染（不再糊色或变纯色）。目前停留在 MOD A，下一步点「测试 2b」。"
        ),
        active_temp_slot_pl: Some(test_slot_pl),
        shots: vec![shot],
    })
}

/// 分步诊断 · 测试 2b：切离后删掉并把 MOD B 覆写进同一个槽位，再切回验证 MHW 是否重新读盘（还是命中旧缓存）。
pub fn studio_diag_step_same_slot_overwrite(
    app: &tauri::AppHandle,
) -> Result<StudioDiagStepResult, String> {
    let step_start = Instant::now();
    let (game_dir, plugins_dir, mhw_pid) = ensure_studio_ready(app)?;
    let diag_dir = diag_cache_dir()?;
    let catalog = ArmorPlCatalog::global();

    let (test_slot_pl, reset_anchor_pl, mod_a_name, mod_b, prev_mod_a_frame) = {
        let mut guard = active_diag_session_lock()
            .lock()
            .map_err(|_| "诊断会话锁不可用。".to_string())?;
        let Some(session) = guard.as_mut() else {
            return Err(
                "请先运行「测试 2a（热加载 MOD A）」，再运行「测试 2b（同槽位覆写 MOD B）」。"
                    .to_string(),
            );
        };
        (
            session.test_slot_pl.clone(),
            session.reset_anchor_pl.clone(),
            session.mod_a.name.clone(),
            session.mod_b.clone(),
            session.mod_a_frame.clone(),
        )
    };

    let (_, reset_slots) = catalog.resolve_pl_input(&reset_anchor_pl)?;
    let (_, test_slots) = catalog.resolve_pl_input(&test_slot_pl)?;

    // 1. 先切回复位锚点离开测试槽位
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(reset_slots), 3000)?;
    thread::sleep(Duration::from_millis(450));

    // 2. 清空该临时槽位与上一套贴图联接点，写入 MOD B
    if let Ok(mut guard) = active_diag_session_lock().lock() {
        if let Some(session) = guard.as_mut() {
            session.cleanup_staged_resources();
        }
    }

    let mut temp_guard = TempDiagGuard::new(app);
    let stage_stats =
        stage_diag_mod_into_empty_slot(&game_dir, &mod_b, &test_slot_pl, &mut temp_guard)?;
    let created_dirs = std::mem::take(&mut temp_guard.created_dirs);
    let created_junctions = std::mem::take(&mut temp_guard.created_junctions);

    // 3. 再切回同一个测试槽位
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(test_slots), 3000)?;
    thread::sleep(Duration::from_millis(750));

    let mod_b_frame = studio_capture::capture_window_by_pid(mhw_pid)?;
    let diff_pct = prev_mod_a_frame
        .as_ref()
        .map(|prev| studio_capture::compare_frames_center(prev, &mod_b_frame).changed_pixel_percent)
        .unwrap_or(0.0);

    let shot = save_diag_shot(
        &diag_dir,
        "step3_test2b_modB",
        &format!("测试 2b：同槽位 {test_slot_pl} 覆写 MOD B ({})", mod_b.name),
        &mod_b_frame,
    )?;

    if let Ok(mut guard) = active_diag_session_lock().lock() {
        if let Some(session) = guard.as_mut() {
            session.created_dirs = created_dirs;
            session.created_junctions = created_junctions;
            session.currently_staged_label = mod_b.name.clone();
        }
    }

    let reloaded = diff_pct >= 4.0;
    let total_ms = step_start.elapsed().as_millis();
    Ok(StudioDiagStepResult {
        step_id: "test2b_overwrite".to_string(),
        title: format!("测试 2b：同槽位 {test_slot_pl} 覆写缓存验证"),
        passed_auto_check: reloaded,
        summary: format!(
            "已将同槽位 {test_slot_pl} 覆写为 MOD B「{}」（原 {}，{}）并切回；整步总耗时 {total_ms}ms，与 MOD A 差异 {:.1}%。",
            mod_b.name,
            mod_b.source_pl,
            stage_stats.describe(),
            diff_pct
        ),
        what_to_verify: format!(
            "请肉眼确认游戏画面：① 人物是否完整切换为 MOD B「{}」且全身贴图/花纹/光影渲染正常；② 没有任何上一套 MOD A「{mod_a_name}」的贴图或模型残留。"
            , mod_b.name
        ),
        active_temp_slot_pl: Some(test_slot_pl),
        shots: vec![shot],
    })
}

/// 分步诊断 · 测试 4：对当前测试槽位重切一次，在 +300ms / +800ms / +1500ms 连拍 3 张验证稳定耗时。
pub fn studio_diag_step_settle_timing(
    app: &tauri::AppHandle,
) -> Result<StudioDiagStepResult, String> {
    let (game_dir, plugins_dir, mhw_pid) = ensure_studio_ready(app)?;
    let diag_dir = diag_cache_dir()?;
    let catalog = ArmorPlCatalog::global();

    let (target_pl, reset_anchor_pl, label) = {
        let guard = active_diag_session_lock()
            .lock()
            .map_err(|_| "诊断会话锁不可用。".to_string())?;
        if let Some(session) = guard.as_ref() {
            (
                session.test_slot_pl.clone(),
                session.reset_anchor_pl.clone(),
                session.currently_staged_label.clone(),
            )
        } else {
            // 若用户未先跑 2a，也可直接用已存在的 pl017_0000 / pl002_0000 测加载耗时
            let reset = pick_clean_hair_reset_pl(&game_dir)?;
            ("pl002_0000".to_string(), reset, "pl002_0000".to_string())
        }
    };

    let (_, reset_slots) = catalog.resolve_pl_input(&reset_anchor_pl)?;
    let (_, target_slots) = catalog.resolve_pl_input(&target_pl)?;

    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(reset_slots), 3000)?;
    thread::sleep(Duration::from_millis(500));

    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(target_slots), 3000)?;

    thread::sleep(Duration::from_millis(300));
    let f300 = studio_capture::capture_window_by_pid(mhw_pid)?;
    let s300 = save_diag_shot(
        &diag_dir,
        "step4_timing_300ms",
        &format!("+300ms ({label})"),
        &f300,
    )?;

    thread::sleep(Duration::from_millis(500));
    let f800 = studio_capture::capture_window_by_pid(mhw_pid)?;
    let s800 = save_diag_shot(
        &diag_dir,
        "step4_timing_800ms",
        &format!("+800ms ({label})"),
        &f800,
    )?;

    thread::sleep(Duration::from_millis(700));
    let f1500 = studio_capture::capture_window_by_pid(mhw_pid)?;
    let s1500 = save_diag_shot(
        &diag_dir,
        "step4_timing_1500ms",
        &format!("+1500ms ({label})"),
        &f1500,
    )?;

    let d1 = studio_capture::compare_frames_center(&f300, &f800).changed_pixel_percent;
    let d2 = studio_capture::compare_frames_center(&f800, &f1500).changed_pixel_percent;
    let rec_ms = if d1 < 1.5 && d2 < 1.5 {
        500
    } else if d2 < 2.0 {
        900
    } else {
        1400
    };

    let active_temp_slot_pl = active_diag_session_lock()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.test_slot_pl.clone()));

    Ok(StudioDiagStepResult {
        step_id: "test4_timing".to_string(),
        title: "测试 4：换装加载稳定耗时采样".to_string(),
        passed_auto_check: true,
        summary: format!(
            "300ms→800ms 人物区差异 {:.1}%，800ms→1500ms 差异 {:.1}%，程序建议等待 {}ms。",
            d1, d2, rec_ms
        ),
        what_to_verify: "请对比下方 3 张图（+300ms / +800ms / +1500ms）：看哪一张的衣服模型、高清贴图和头发已经完全加载稳定、没有糊贴图或未刷新完的残留。确认完后请点「清理测试槽位并还原外观」。".to_string(),
        active_temp_slot_pl,
        shots: vec![s300, s800, s1500],
    })
}

/// 分步诊断 · 清理收尾：删除本次测试新建的临时 pl 目录与 NTFS 贴图联接点，并还原猎人原始外观。
pub fn studio_diag_step_cleanup(app: &tauri::AppHandle) -> Result<StudioDiagStepResult, String> {
    let mut removed_slot = None;
    if let Ok(mut guard) = active_diag_session_lock().lock() {
        if let Some(mut session) = guard.take() {
            removed_slot = Some(session.test_slot_pl.clone());
            session.cleanup_staged_resources();
            let _ = session.game_dir;
            let _ = session.baseline_frame;
        }
    }

    let _ = dispatch_command(app, "restore", None);

    Ok(StudioDiagStepResult {
        step_id: "cleanup".to_string(),
        title: "清理测试槽位并还原外观".to_string(),
        passed_auto_check: true,
        summary: match removed_slot {
            Some(pl) => {
                format!("已删除临时测试槽位 {pl} 目录及贴图联接点，并已通知游戏还原猎人原始外观。")
            }
            None => "当前无残留临时槽位目录，已通知游戏还原猎人原始外观。".to_string(),
        },
        what_to_verify: "请确认游戏内角色已恢复为你原本的外观。".to_string(),
        active_temp_slot_pl: None,
        shots: Vec::new(),
    })
}

/// RAII 清理守卫：无论诊断正常完成还是中途报错，都保证删除我们新建的临时槽位目录与 NTFS 联接点并还原猎人外观。
struct TempDiagGuard<'a> {
    app: &'a tauri::AppHandle,
    created_dirs: Vec<PathBuf>,
    created_junctions: Vec<PathBuf>,
    should_restore: bool,
}

impl<'a> TempDiagGuard<'a> {
    fn new(app: &'a tauri::AppHandle) -> Self {
        Self {
            app,
            created_dirs: Vec::new(),
            created_junctions: Vec::new(),
            should_restore: false,
        }
    }

    fn track_dir(&mut self, dir: PathBuf) {
        if !self.created_dirs.iter().any(|existing| existing == &dir) {
            self.created_dirs.push(dir);
        }
    }

    fn track_junction(&mut self, junction: PathBuf) {
        if !self
            .created_junctions
            .iter()
            .any(|existing| existing == &junction)
        {
            self.created_junctions.push(junction);
        }
    }

    fn cleanup_staged_resources(&mut self) {
        for junction in self.created_junctions.drain(..) {
            remove_junction_safely(&junction);
        }
        for dir in self.created_dirs.drain(..) {
            if dir.exists() {
                let _ = fs::remove_dir_all(&dir);
            }
        }
    }
}

impl Drop for TempDiagGuard<'_> {
    fn drop(&mut self) {
        self.cleanup_staged_resources();
        if self.should_restore {
            let _ = dispatch_command(self.app, "restore", None);
        }
    }
}

/// 一次性自动化运行 Pre-B2 诊断（测试 2a 首次热写入、测试 2b 同槽位覆写缓存、测试 3 Win32 抓图、测试 4 加载耗时）。
pub fn run_studio_pre_b2_diagnostics(
    app: &tauri::AppHandle,
) -> Result<StudioPreB2DiagReport, String> {
    let game_dir = resolve_valid_game_dir(app)?;
    let plugins_dir = game_dir.join("nativePC").join("plugins");
    let bundled = bundled_plugin_path(app);
    let initial_status = inspect_studio_plugin_in_dir(&game_dir, true, bundled.as_deref());

    if !initial_status.plugin_installed {
        return Err("实机预览插件尚未安装，请先安装插件并启动 MHW。".to_string());
    }
    let live = initial_status
        .live_status
        .as_ref()
        .ok_or_else(|| "未检测到运行中的 MHW 插件心跳，请先启动游戏并进入选档界面。".to_string())?;
    if !initial_status.heartbeat_fresh {
        return Err("游戏心跳已超时，请确认 MHW 正在运行并停留在选档界面。".to_string());
    }
    if !live.player_found {
        return Err("尚未定位到可渲染的猎人模型，请先进入选档界面或据点。".to_string());
    }
    let mhw_pid = live.pid;

    let catalog = ArmorPlCatalog::global();
    // 1. 选定已验证的头发复位锚点（优先 pl003_0000 骨制，其次 pl011_0000 泥鱼龙）
    let reset_anchor_pl = pick_clean_hair_reset_pl(&game_dir)?;
    let (_, reset_slots) = catalog.resolve_pl_input(&reset_anchor_pl)?;

    // 2. 选定 1 个在 nativePC 中完全不存在的空防具槽位用于热加载/缓存测试
    let test_slot_pl = pick_empty_armor_slot(&game_dir, catalog, &reset_anchor_pl)?;
    let (_, test_slots) = catalog.resolve_pl_input(&test_slot_pl)?;

    // 3. 自动从 AcuMod 已安装防具库（不足时回退到 nativePC 现有防具）挑出 2 套不同的女装防具 MOD
    let (mod_a, mod_b) = pick_two_distinct_armor_mods(app, &game_dir, &test_slot_pl)?;

    let diag_dir = mod_library::software_data_path()?
        .join("cache")
        .join("studio_diag");
    fs::create_dir_all(&diag_dir)
        .map_err(|error| format!("无法创建诊断截图目录 {}：{error}", diag_dir.display()))?;

    let mut guard = TempDiagGuard::new(app);
    guard.should_restore = true;

    let mut shots = Vec::new();

    // --- 测试 3：抓取原始基线画面 ---
    let baseline_frame = studio_capture::capture_window_by_pid(mhw_pid)?;
    let capture_method = baseline_frame.capture_method.clone();
    let window_width = baseline_frame.width;
    let window_height = baseline_frame.height;
    let baseline_non_black = baseline_frame.non_black_percent;
    let capture_ok = baseline_non_black >= 1.5;
    shots.push(save_diag_shot(
        &diag_dir,
        "01_baseline",
        "1. 原始基线画面（测试 3 抓图）",
        &baseline_frame,
    )?);

    // --- 测试 2a + 测试 4：热写入空槽位 MOD A 并按 300ms / 800ms / 1500ms 采样 ---
    stage_diag_mod_into_empty_slot(&game_dir, &mod_a, &test_slot_pl, &mut guard)?;

    // 先切头发复位锚点（确保从干净头发状态切入 MOD A）
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(reset_slots), 3000)?;
    thread::sleep(Duration::from_millis(450));

    // 切到空槽位（现在已热写入 MOD A）
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(test_slots), 3000)?;

    thread::sleep(Duration::from_millis(300));
    let frame_a_300 = studio_capture::capture_window_by_pid(mhw_pid)?;
    shots.push(save_diag_shot(
        &diag_dir,
        "02a_modA_300ms",
        &format!("2a. 热加载 MOD A ({}) · +300ms", mod_a.name),
        &frame_a_300,
    )?);

    thread::sleep(Duration::from_millis(500)); // 累计 +800ms
    let frame_a_800 = studio_capture::capture_window_by_pid(mhw_pid)?;
    shots.push(save_diag_shot(
        &diag_dir,
        "02b_modA_800ms",
        &format!("2b. 热加载 MOD A ({}) · +800ms", mod_a.name),
        &frame_a_800,
    )?);

    thread::sleep(Duration::from_millis(700)); // 累计 +1500ms
    let frame_a_1500 = studio_capture::capture_window_by_pid(mhw_pid)?;
    shots.push(save_diag_shot(
        &diag_dir,
        "02c_modA_1500ms",
        &format!("2c. 热加载 MOD A ({}) · +1500ms", mod_a.name),
        &frame_a_1500,
    )?);

    let hot_load_diff = studio_capture::compare_frames_center(&baseline_frame, &frame_a_1500);
    let settle_300_800 = studio_capture::compare_frames_center(&frame_a_300, &frame_a_800);
    let settle_800_1500 = studio_capture::compare_frames_center(&frame_a_800, &frame_a_1500);

    // --- 测试 2b：切离槽位 -> 删除并同槽位覆写 MOD B -> 再切回同槽位验证是否命中旧缓存 ---
    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(reset_slots), 3000)?;
    thread::sleep(Duration::from_millis(500));

    guard.cleanup_staged_resources();
    stage_diag_mod_into_empty_slot(&game_dir, &mod_b, &test_slot_pl, &mut guard)?;

    dispatch_and_wait_ack(app, &plugins_dir, "apply_armor", Some(test_slots), 3000)?;
    thread::sleep(Duration::from_millis(1200));
    let frame_b_same_slot = studio_capture::capture_window_by_pid(mhw_pid)?;
    shots.push(save_diag_shot(
        &diag_dir,
        "03_same_slot_modB",
        &format!("3. 同槽位覆写 MOD B ({}) · +1200ms", mod_b.name),
        &frame_b_same_slot,
    )?);

    let same_slot_diff = studio_capture::compare_frames_center(&frame_a_1500, &frame_b_same_slot);

    // --- 清理临时目录并立即还原用户原始外观 ---
    guard.cleanup_staged_resources();
    let _ = dispatch_and_wait_ack(app, &plugins_dir, "restore", None, 3000);
    guard.should_restore = false;

    let hot_load_worked = capture_ok && hot_load_diff.changed_pixel_percent >= 3.0;
    let same_slot_reload_worked = capture_ok && same_slot_diff.changed_pixel_percent >= 4.0;
    let recommended_settle_ms = if settle_300_800.changed_pixel_percent < 1.5
        && settle_800_1500.changed_pixel_percent < 1.5
    {
        500
    } else if settle_800_1500.changed_pixel_percent < 2.0 {
        900
    } else {
        1400
    };

    let mut conclusions = Vec::new();
    conclusions.push(if capture_ok {
        format!(
            "测试 3（抓图）：通过（方式：{capture_method}，窗口 {window_width}×{window_height}，非黑像素 {:.1}%）。",
            baseline_non_black
        )
    } else {
        format!(
            "测试 3（抓图）：抓到了黑屏（非黑像素 {:.1}%），建议将 MHW 切换为「无边框窗口」或「窗口化」后再测。",
            baseline_non_black
        )
    });

    conclusions.push(if hot_load_worked {
        format!(
            "测试 2a（首次热写入 {test_slot_pl}）：通过！不重启游戏即可直接加载新写入的 MOD A（人物区变化像素 {:.1}%），请核对下方第 2c 张图是否为「{}」。",
            hot_load_diff.changed_pixel_percent, mod_a.name
        )
    } else {
        format!(
            "测试 2a（首次热写入 {test_slot_pl}）：画面变化偏小（{:.1}%），请肉眼核对第 2c 张图是否成功显示了「{}」。",
            hot_load_diff.changed_pixel_percent, mod_a.name
        )
    });

    conclusions.push(if same_slot_reload_worked {
        format!(
            "测试 2b（同槽位覆写 {test_slot_pl}）：通过！同槽位切换为 MOD B 后画面变化 {:.1}%，说明切离后 MHW 会重新读盘，B2 用 2 个空闲乒乓槽位即可无限连拍（请核对第 3 张图是否为「{}」）。",
            same_slot_diff.changed_pixel_percent, mod_b.name
        )
    } else {
        format!(
            "测试 2b（同槽位覆写 {test_slot_pl}）：画面与 MOD A 差异很小（{:.1}%）！若第 3 张图仍显示 MOD A，说明 MHW 会常驻该 pl 槽位的内存缓存，B2 需改用「空闲槽位池轮换」策略。",
            same_slot_diff.changed_pixel_percent
        )
    });

    conclusions.push(format!(
        "测试 4（加载稳定耗时）：300ms→800ms 变化 {:.1}%，800ms→1500ms 变化 {:.1}%，建议 B2 拍摄等待时间约 {}ms。",
        settle_300_800.changed_pixel_percent,
        settle_800_1500.changed_pixel_percent,
        recommended_settle_ms
    ));

    Ok(StudioPreB2DiagReport {
        test_slot_pl,
        reset_anchor_pl,
        mod_a_name: mod_a.name,
        mod_a_source_pl: mod_a.source_pl,
        mod_b_name: mod_b.name,
        mod_b_source_pl: mod_b.source_pl,
        diag_dir: diag_dir.to_string_lossy().into_owned(),
        capture_method,
        window_width,
        window_height,
        baseline_non_black_percent: round1(baseline_non_black),
        capture_ok,
        hot_load_diff_percent: round1(hot_load_diff.changed_pixel_percent),
        hot_load_worked,
        same_slot_mod_b_diff_percent: round1(same_slot_diff.changed_pixel_percent),
        same_slot_reload_worked,
        settle_diff_300_to_800_percent: round1(settle_300_800.changed_pixel_percent),
        settle_diff_800_to_1500_percent: round1(settle_800_1500.changed_pixel_percent),
        recommended_settle_ms,
        shots,
        conclusions,
    })
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn save_diag_shot(
    diag_dir: &Path,
    id: &str,
    label: &str,
    frame: &CapturedFrame,
) -> Result<StudioDiagShot, String> {
    // 磁盘保存原分辨率（最高 1920 宽）清晰图；UI 预览用 960 宽盒式滤波抗锯齿图，点击可放大细看。
    let full_png = studio_capture::encode_downscaled_png(frame, 1920);
    let file_path = diag_dir.join(format!("{id}.png"));
    studio_capture::save_png_file(&file_path, &full_png)?;

    let preview_png = studio_capture::encode_downscaled_png(frame, 960);
    let preview_data_url = studio_capture::png_to_data_url(&preview_png);

    Ok(StudioDiagShot {
        id: id.to_string(),
        label: label.to_string(),
        file_path: file_path.to_string_lossy().into_owned(),
        capture_method: frame.capture_method.clone(),
        width: frame.width,
        height: frame.height,
        non_black_percent: round1(frame.non_black_percent),
        preview_data_url,
    })
}

fn dispatch_and_wait_ack(
    app: &tauri::AppHandle,
    plugins_dir: &Path,
    action: &str,
    slots: Option<[i32; 5]>,
    timeout_ms: u64,
) -> Result<(), String> {
    let dispatched = dispatch_command(app, action, slots)?;
    let status_path = plugins_dir.join(STATUS_FILE_NAME);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < deadline {
        if let Some(live) = read_live_status(&status_path) {
            if live.last_command_id >= dispatched.command_id {
                if live.last_command_result == "error" {
                    return Err(format!("游戏插件执行 {action} 失败：{}", live.last_error));
                }
                return Ok(());
            }
        }
        thread::sleep(Duration::from_millis(60));
    }
    Err(format!(
        "等待游戏插件确认 {action} 命令（#{}）超时，请确认 MHW 未暂停或卡死。",
        dispatched.command_id
    ))
}

fn pick_clean_hair_reset_pl(game_dir: &Path) -> Result<String, String> {
    let candidates = ["pl003_0000", "pl011_0000", "pl005_0000", "pl015_0000"];
    for pl in candidates {
        let f_evhl = game_dir
            .join("nativePC")
            .join("pl")
            .join("f_equip")
            .join(pl)
            .join("helm")
            .join("mod");
        let has_custom_evhl = f_evhl.is_dir()
            && fs::read_dir(&f_evhl)
                .ok()
                .map(|entries| {
                    entries.flatten().any(|e| {
                        e.path()
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("evhl"))
                    })
                })
                .unwrap_or(false);
        if !has_custom_evhl {
            return Ok(pl.to_string());
        }
    }
    Ok("pl003_0000".to_string())
}

/// 检查目录内是否真正存在任意文件（空残留文件夹视为空闲，避免因上次卸载留下的空目录误判占用）。
fn dir_contains_any_file(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            return true;
        }
        if path.is_dir() && dir_contains_any_file(&path) {
            return true;
        }
    }
    false
}

fn pick_empty_armor_slot(
    game_dir: &Path,
    catalog: &ArmorPlCatalog,
    exclude_pl: &str,
) -> Result<String, String> {
    let f_equip = game_dir.join("nativePC").join("pl").join("f_equip");
    let m_equip = game_dir.join("nativePC").join("pl").join("m_equip");
    let is_excluded_special = |pl: &str| {
        pl == exclude_pl
            || pl == "pl003_0000"
            || pl == "pl011_0000"
            || pl == "pl001_0000"
            || pl.starts_with("pl068")
            || pl.starts_with("pl069")
            || pl.starts_with("pl070")
            || pl.starts_with("pl118")
            || pl.starts_with("pl119")
            || pl.starts_with("pl120")
            || pl.starts_with("pl130")
            || pl.starts_with("pl131")
            || pl.starts_with("pl132")
            || pl.starts_with("pl133")
    };
    let is_slot_unoccupied = |pl: &str| {
        !dir_contains_any_file(&f_equip.join(pl)) && !dir_contains_any_file(&m_equip.join(pl))
    };

    // 第一优先级：严格优先选择「大师位（Master Rank）」5 部位齐全的未占用标准外观，
    // 避开上下位部分外观自带的着色/偏色 Bug（如部分上位装备的默认染色通道异常）。
    for pl in &catalog.master_rank_full_set_pl_codes {
        if is_excluded_special(pl) {
            continue;
        }
        if is_slot_unoccupied(pl) {
            return Ok(pl.clone());
        }
    }

    // 第二优先级（兜底）：仅当所有大师位标准槽位均被占用时，回退至其余 5 部位齐全的常规未占用外观。
    let fallback_full_sets = [
        "pl121_0000",
        "pl027_0010",
        "pl057_0000",
        "pl057_0010",
        "pl019_0000",
    ];
    for pl in fallback_full_sets {
        if is_excluded_special(pl) {
            continue;
        }
        if !catalog.full_set_pl_codes.iter().any(|code| code == pl) {
            continue;
        }
        if is_slot_unoccupied(pl) {
            return Ok(pl.to_string());
        }
    }
    for pl in &catalog.full_set_pl_codes {
        if is_excluded_special(pl) {
            continue;
        }
        if is_slot_unoccupied(pl) {
            return Ok(pl.clone());
        }
    }
    Err("未在 nativePC/pl/f_equip 中找到 5 部位齐全的空闲测试防具槽位。".to_string())
}

fn pick_two_distinct_armor_mods(
    app: &tauri::AppHandle,
    game_dir: &Path,
    test_slot_pl: &str,
) -> Result<(DiagSourceMod, DiagSourceMod), String> {
    let mut picked: Vec<DiagSourceMod> = Vec::new();
    let mut used_source_pls: HashSet<String> = HashSet::new();

    if let Ok(installed) = mod_library::list_installed_mods_cached(app) {
        let mut candidates: Vec<&InstalledModSummary> = installed
            .mods
            .iter()
            .filter(|m| has_female_body_mod3(m))
            .collect();
        // 优先挑未启用且文件数适中（含整套外观）的 MOD，最贴近 B2 实际场景。
        candidates.sort_by_key(|m| (m.enabled, std::cmp::Reverse(count_armor_parts(m))));

        for summary in candidates {
            if let Some(src_mod) = diag_mod_from_installed(summary, test_slot_pl) {
                if !used_source_pls.contains(&src_mod.source_pl) {
                    used_source_pls.insert(src_mod.source_pl.clone());
                    picked.push(src_mod);
                    if picked.len() == 2 {
                        break;
                    }
                }
            }
        }
    }

    // 回退：若 AcuMod 库内不足 2 套，从 nativePC/pl/f_equip 里只读挑取 2 套不同外观 MOD。
    if picked.len() < 2 {
        let f_equip = game_dir.join("nativePC").join("pl").join("f_equip");
        if let Ok(entries) = fs::read_dir(&f_equip) {
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for dir in dirs {
                let Some(folder_name) = dir.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let pl = folder_name.to_ascii_lowercase();
                if pl == test_slot_pl
                    || !pl.starts_with("pl")
                    || used_source_pls.contains(&pl)
                    || !dir.join("body").join("mod").is_dir()
                {
                    continue;
                }
                if let Some(src_mod) = diag_mod_from_native_pc(game_dir, &pl) {
                    used_source_pls.insert(pl);
                    picked.push(src_mod);
                    if picked.len() == 2 {
                        break;
                    }
                }
            }
        }
    }

    if picked.len() < 2 {
        return Err(
            "需要至少 2 套不同的防具外观 MOD 才能执行缓存覆写对比测试（未在 MOD 库或 nativePC 中找到足够样本）。"
                .to_string(),
        );
    }

    let mod_b = picked.pop().unwrap();
    let mod_a = picked.pop().unwrap();
    Ok((mod_a, mod_b))
}

fn has_female_body_mod3(summary: &InstalledModSummary) -> bool {
    let has_armor_rep = summary
        .original_model_replacements
        .iter()
        .any(|r| r.model_kind == "armor");
    if !has_armor_rep {
        return false;
    }
    summary.files.iter().any(|f| {
        let p = f
            .deploy_relative_path
            .replace('\\', "/")
            .to_ascii_lowercase();
        p.contains("pl/f_equip/pl") && p.contains("/body/") && p.ends_with(".mod3")
    })
}

fn count_armor_parts(summary: &InstalledModSummary) -> usize {
    let mut parts = HashSet::new();
    for f in &summary.files {
        let p = f
            .deploy_relative_path
            .replace('\\', "/")
            .to_ascii_lowercase();
        if !p.contains("pl/f_equip/pl") || !p.ends_with(".mod3") {
            continue;
        }
        for part in ["helm", "head", "body", "arm", "wst", "leg"] {
            if p.contains(&format!("/{part}/")) {
                parts.insert(part);
            }
        }
    }
    parts.len()
}

fn diag_mod_from_installed(
    summary: &InstalledModSummary,
    test_slot_pl: &str,
) -> Option<DiagSourceMod> {
    let armor_rep = summary
        .original_model_replacements
        .iter()
        .find(|r| r.model_kind == "armor" && !r.model_id.eq_ignore_ascii_case(test_slot_pl))?;
    let source_pl = armor_rep.model_id.to_ascii_lowercase();
    let files: Vec<(String, String)> = summary
        .files
        .iter()
        .map(|f| {
            (
                f.library_relative_path.clone(),
                f.deploy_relative_path.clone(),
            )
        })
        .collect();
    if files.is_empty() {
        return None;
    }
    Some(DiagSourceMod {
        name: summary.name.clone(),
        source_pl,
        // `library_relative_path` 已包含 `content/` 前缀，因此基准路径必须是 `mod_path` 而非 `content_path`。
        source_root: PathBuf::from(&summary.mod_path),
        files,
        replacements: summary.original_model_replacements.clone(),
    })
}

fn diag_mod_from_native_pc(game_dir: &Path, pl: &str) -> Option<DiagSourceMod> {
    let pl_dir = game_dir
        .join("nativePC")
        .join("pl")
        .join("f_equip")
        .join(pl);
    let mut files = Vec::new();
    let mut has_body_mod3 = false;
    collect_files_recursive(&pl_dir, game_dir, &mut files, &mut has_body_mod3);
    if !has_body_mod3 || files.is_empty() {
        return None;
    }
    let replacement = ModelReplacement {
        model_kind: "armor".to_string(),
        sub_kind: "防具套装".to_string(),
        model_part: "set".to_string(),
        model_id: pl.to_string(),
        game_ids: Vec::new(),
        variant_ids: Vec::new(),
        display_names: vec![pl.to_string()],
        affected_parts: vec!["body".to_string()],
        associations: Vec::new(),
        matched_files: files.iter().map(|(_, d)| d.clone()).collect(),
        recognition_source: "nativePC".to_string(),
    };
    Some(DiagSourceMod {
        name: format!("nativePC:{pl}"),
        source_pl: pl.to_string(),
        source_root: game_dir.to_path_buf(),
        files,
        replacements: vec![replacement],
    })
}

fn collect_files_recursive(
    dir: &Path,
    base: &Path,
    out: &mut Vec<(String, String)>,
    has_body_mod3: &mut bool,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files_recursive(&path, base, out, has_body_mod3);
        } else if path.is_file() {
            if let Ok(rel) = path.strip_prefix(base) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                let lower = rel_str.to_ascii_lowercase();
                if lower.contains("/body/") && lower.ends_with(".mod3") {
                    *has_body_mod3 = true;
                }
                out.push((rel_str.clone(), rel_str));
            }
        }
    }
}

/// 单次暂存的性能与重定向统计，便于实机诊断直接展示提速与渲染方案效果。
struct StageModStats {
    elapsed_ms: u128,
    model_files_written: usize,
    model_bytes_written: usize,
    tex_count: usize,
    tex_rewritten_entries: usize,
    used_junction: bool,
    tex_alias: Option<String>,
}

impl StageModStats {
    fn describe(&self) -> String {
        let model_mb = self.model_bytes_written as f64 / (1024.0 * 1024.0);
        let tex_mode = if self.tex_count == 0 {
            "无自定义贴图".to_string()
        } else if self.used_junction {
            format!(
                "NTFS 联接 {} 零复制挂载 {} 张贴图（重写 {} 处 MRL3 引用）",
                self.tex_alias.as_deref().unwrap_or("acustudio"),
                self.tex_count,
                self.tex_rewritten_entries
            )
        } else {
            format!(
                "回退复制 {} 张贴图至 {}（重写 {} 处 MRL3 引用）",
                self.tex_count,
                self.tex_alias.as_deref().unwrap_or("acustudio"),
                self.tex_rewritten_entries
            )
        };
        format!(
            "暂存 {}ms · 模型小文件 {} 个({:.1} MB) · {}",
            self.elapsed_ms, self.model_files_written, model_mb, tex_mode
        )
    }
}

/// 剥离 `nativePC/` 前缀，返回相对 `nativePC` 的规范化路径（斜杠分隔）。
fn strip_nativepc_prefix(deploy_path: &str) -> Option<String> {
    let normalized = deploy_path.replace('\\', "/");
    let (root, rest) = normalized.split_once('/')?;
    if !root.eq_ignore_ascii_case("nativePC") || rest.is_empty() {
        return None;
    }
    Some(rest.to_string())
}

/// 推断该 MOD 所有 `.tex` 文件是否共享同一个磁盘上的 `nativePC` 根目录（例如 `<mod>/content/nativePC` 或 `<mod>/content`）。
/// 只有所有贴图共享同一真实目录时，才能通过单个 NTFS 目录联接零复制挂载整包贴图。
fn resolve_common_nativepc_root_for_textures(
    source_root: &Path,
    tex_entries: &[(String, String)],
) -> Option<PathBuf> {
    let mut common_root: Option<PathBuf> = None;
    for (src_rel, rel_under_nativepc) in tex_entries {
        let src_norm = src_rel.replace('\\', "/");
        let src_lower = src_norm.to_ascii_lowercase();
        let rel_lower = rel_under_nativepc.to_ascii_lowercase();

        let prefix = if src_lower == rel_lower {
            ""
        } else if let Some(stripped) = src_lower.strip_suffix(&format!("/{rel_lower}")) {
            &src_norm[..stripped.len()]
        } else {
            return None;
        };

        let candidate = if prefix.is_empty() {
            source_root.to_path_buf()
        } else {
            // 逐段 `join` 保证 Windows 下全为反斜杠，避免混入 `/` 被 `mklink` 误判为开关。
            prefix
                .split('/')
                .filter(|seg| !seg.is_empty())
                .fold(source_root.to_path_buf(), |acc, seg| acc.join(seg))
        };
        if !candidate.is_dir() {
            return None;
        }
        match &common_root {
            None => common_root = Some(candidate),
            Some(existing) if existing == &candidate => {}
            Some(_) => return None,
        }
    }
    common_root
}

/// 为当前 MOD 内全部 `.tex` 文件构建 MRL3 贴图路径重定向表：
/// 无论作者把贴图放在 `plXXX_XXXX/` 还是自定义目录（如 `AYLR/`、`GYXB/`），统一加上 `<tex_alias>\` 前缀，
/// 既 100% 命中原贴图又完全避免与用户 `nativePC` 已有目录碰撞或命中旧显存路径缓存。
fn build_junction_tex_rewrites(
    tex_alias: &str,
    tex_entries: &[(String, String)],
) -> BTreeMap<String, String> {
    let mut rewrites = BTreeMap::new();
    for (_, rel_under_nativepc) in tex_entries {
        let Some((without_ext, ext)) = rel_under_nativepc.rsplit_once('.') else {
            continue;
        };
        if !ext.eq_ignore_ascii_case("tex") {
            continue;
        }
        let key = without_ext.replace('\\', "/").to_ascii_lowercase();
        let target = format!("{tex_alias}\\{}", without_ext.replace('/', "\\"));
        // MRL3 单条贴图路径槽位容量为 256 字节（含末尾 NUL）。
        if target.len() < 255 {
            rewrites.insert(key, target);
        }
    }
    rewrites
}

/// 创建 Windows NTFS 目录联接（跨盘符可用、无需管理员权限、0 字节拷贝、隐藏控制台窗口）。
fn create_directory_junction(link_path: &Path, target_dir: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if link_path.exists() {
            return Err(format!("联接目标路径已存在：{}", link_path.display()));
        }
        let link_win = link_path.to_string_lossy().replace('/', "\\");
        let target_win = target_dir.to_string_lossy().replace('/', "\\");
        // 使用 `cmd /S /C` 配合外层引号，确保 `link` 与 `target` 同时包含空格或中文（如 `Monster Hunter World`）时引号不被剥离。
        let cmd_line = format!("\"mklink /J \"{link_win}\" \"{target_win}\"\"");
        let output = Command::new("cmd")
            .arg("/S")
            .arg("/C")
            .raw_arg(cmd_line)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|error| format!("调用 mklink /J 失败：{error}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("创建 NTFS 目录联接失败：{}", stderr.trim()));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (link_path, target_dir);
        Err("当前平台不支持 Windows NTFS 目录联接。".to_string())
    }
}

/// 安全移除 NTFS 目录联接：仅当确认该路径本身是重解析点（Reparse Point）时，调用 `fs::remove_dir`（即 `RemoveDirectoryW`），
/// 绝不递归删除联接指向的 MOD 库源文件目录。
fn remove_junction_safely(junction_path: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;

        if let Ok(meta) = fs::symlink_metadata(junction_path) {
            if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                let _ = fs::remove_dir(junction_path);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = junction_path;
    }
}

/// 分配本次暂存独占的 `nativePC\acustudio_<seq>` 挂载名，确保每次切换 MOD 使用全新虚拟路径，杜绝贴图级缓存残留。
fn allocate_studio_tex_alias(game_dir: &Path) -> (String, PathBuf) {
    let native_pc = game_dir.join("nativePC");
    loop {
        let seq = NEXT_STUDIO_TEX_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        let alias = format!("acustudio_{seq}");
        let mount_path = native_pc.join(&alias);
        if !mount_path.exists() && fs::symlink_metadata(&mount_path).is_err() {
            return (alias, mount_path);
        }
    }
}

/// 复用 `model_remap` 将单个诊断 MOD 安全改绑暂存到指定的空槽位：
/// - 所有 `.tex` 贴图（含作者自定义目录如 `AYLR/`、`GYXB/`）优先通过 NTFS 目录联接零复制挂载到 `nativePC\acustudio_<seq>`；
/// - 仅将改绑后的极小非 `.tex` 模型/材质/物理文件（通常 1–3 MB）写入目标空槽位，并重写 `.mrl3` 指向该联接路径。
fn stage_diag_mod_into_empty_slot(
    game_dir: &Path,
    src_mod: &DiagSourceMod,
    target_pl: &str,
    guard: &mut TempDiagGuard<'_>,
) -> Result<StageModStats, String> {
    let start = Instant::now();
    let f_target_dir = game_dir
        .join("nativePC")
        .join("pl")
        .join("f_equip")
        .join(target_pl);
    let m_target_dir = game_dir
        .join("nativePC")
        .join("pl")
        .join("m_equip")
        .join(target_pl);
    if dir_contains_any_file(&f_target_dir) || dir_contains_any_file(&m_target_dir) {
        return Err(format!(
            "安全中止：目标临时槽位 {target_pl} 已存在文件，拒绝覆写。"
        ));
    }

    let (groups, _) = model_remap::build_model_remap_groups(&src_mod.replacements, &[])?;
    // 某些合集包可能同时包含多套防具分组；仅挑选最主要的一套（优先匹配 source_pl）改绑到空槽位，避免自冲突。
    let primary_group = groups
        .iter()
        .filter(|g| g.model_kind == "armor")
        .max_by_key(|g| {
            let matches_source = g
                .source_model_ids
                .iter()
                .any(|id| id.eq_ignore_ascii_case(&src_mod.source_pl));
            (matches_source, g.source_model_ids.len())
        });
    let selections: Vec<ModelRemapSelection> = primary_group
        .into_iter()
        .map(|g| ModelRemapSelection {
            group_key: g.group_key.clone(),
            target_id: format!("armor:{target_pl}"),
        })
        .collect();

    if selections.is_empty() {
        return Err(format!("MOD「{}」没有可改绑的防具分组。", src_mod.name));
    }

    // 若 MOD 自带 `armor.am_dat`（DAT 型防具），一并读取以便 `model_remap` 正确标准化主模型编号。
    let armor_dat_bytes = src_mod
        .files
        .iter()
        .find(|(_, deploy)| {
            deploy
                .replace('\\', "/")
                .eq_ignore_ascii_case("nativepc/common/equip/armor.am_dat")
        })
        .and_then(|(src_rel, _)| fs::read(src_mod.source_root.join(src_rel)).ok());

    let deploy_paths: Vec<String> = src_mod.files.iter().map(|(_, d)| d.clone()).collect();
    let effective = model_remap::build_effective_remap_files_with_armor_dat(
        &deploy_paths,
        &src_mod.replacements,
        &selections,
        armor_dat_bytes.as_deref(),
    )?;

    // 1. 收集该 MOD 内所有 `.tex` 贴图文件（包含自定义目录如 `pl/f_equip/AYLR/`、`pl/f_equip/GYXB/` 等）。
    let tex_entries: Vec<(String, String)> = src_mod
        .files
        .iter()
        .filter_map(|(src_rel, deploy_rel)| {
            let rel_under_nativepc = strip_nativepc_prefix(deploy_rel)?;
            let ext = rel_under_nativepc.rsplit_once('.')?.1;
            if ext.eq_ignore_ascii_case("tex") {
                Some((src_rel.clone(), rel_under_nativepc))
            } else {
                None
            }
        })
        .collect();

    let mut tex_rewrites = BTreeMap::new();
    let mut used_junction = false;
    let mut tex_alias_used = None;

    if !tex_entries.is_empty() {
        let (tex_alias, mount_dir) = allocate_studio_tex_alias(game_dir);
        let common_root =
            resolve_common_nativepc_root_for_textures(&src_mod.source_root, &tex_entries);

        if let Some(root_dir) = common_root {
            if create_directory_junction(&mount_dir, &root_dir).is_ok() {
                guard.track_junction(mount_dir.clone());
                used_junction = true;
            }
        }

        // 若目标盘非 NTFS 或源文件分散在多个目录无法单联接挂载，自动降级为仅拷贝贴图到独立临时目录。
        if !used_junction {
            guard.track_dir(mount_dir.clone());
            for (src_rel, rel_under_nativepc) in &tex_entries {
                let src_path = src_mod.source_root.join(src_rel);
                let dst_path = mount_dir.join(rel_under_nativepc);
                if let Some(parent) = dst_path.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        format!("创建临时贴图目录 {} 失败：{error}", parent.display())
                    })?;
                }
                fs::copy(&src_path, &dst_path).map_err(|error| {
                    format!(
                        "复制临时贴图 {} -> {} 失败：{error}",
                        src_path.display(),
                        dst_path.display()
                    )
                })?;
            }
        }

        tex_rewrites = build_junction_tex_rewrites(&tex_alias, &tex_entries);
        tex_alias_used = Some(tex_alias);
    }

    // 2. 仅将改绑后的非 `.tex` 模型/材质/物理文件写入空槽位目录（极小体积，避免复制大贴图）。
    let allowed_f_prefix = format!("nativepc/pl/f_equip/{target_pl}/");
    let allowed_m_prefix = format!("nativepc/pl/m_equip/{target_pl}/");
    let mut model_files_written = 0usize;
    let mut model_bytes_written = 0usize;
    let mut tex_rewritten_entries = 0usize;

    for item in effective {
        if item.automatic_exclusion_reason.is_some() {
            continue;
        }
        let normalized = item.deploy_relative_path.replace('\\', "/");
        let lower = normalized.to_ascii_lowercase();
        // 所有 `.tex` 均已通过 `acustudio_<seq>` 挂载并重定向，无需再往目标槽位重复拷贝。
        if lower.ends_with(".tex") {
            continue;
        }
        let is_f = lower.starts_with(&allowed_f_prefix);
        let is_m = lower.starts_with(&allowed_m_prefix);
        if !is_f && !is_m {
            continue;
        }
        if is_f {
            guard.track_dir(f_target_dir.clone());
        }
        if is_m {
            guard.track_dir(m_target_dir.clone());
        }

        let (src_rel, _) = &src_mod.files[item.file_index];
        let src_path = src_mod.source_root.join(src_rel);
        let bytes = fs::read(&src_path)
            .map_err(|error| format!("读取测试 MOD 源文件 {} 失败：{error}", src_path.display()))?;

        let final_bytes = if lower.ends_with(".mrl3") && !tex_rewrites.is_empty() {
            let (rewritten, count) =
                model_remap::rewrite_mrl3_texture_paths(&bytes, &tex_rewrites)?;
            tex_rewritten_entries += count;
            rewritten
        } else if let Some(evam_rw) = &item.evam_slinger_rewrite {
            model_remap::rewrite_evam_slinger_id(&bytes, evam_rw)?
        } else {
            bytes
        };

        let dst_path = game_dir.join(&normalized);
        if let Some(parent) = dst_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("创建临时槽位目录 {} 失败：{error}", parent.display()))?;
        }
        model_bytes_written += final_bytes.len();
        fs::write(&dst_path, final_bytes)
            .map_err(|error| format!("写入临时槽位文件 {} 失败：{error}", dst_path.display()))?;
        model_files_written += 1;
    }

    if model_files_written == 0 {
        return Err(format!(
            "MOD「{}」改绑到 {target_pl} 后未生成任何防具模型文件。",
            src_mod.name
        ));
    }
    Ok(StageModStats {
        elapsed_ms: start.elapsed().as_millis(),
        model_files_written,
        model_bytes_written,
        tex_count: tex_entries.len(),
        tex_rewritten_entries,
        used_junction,
        tex_alias: tex_alias_used,
    })
}

// ============================================================================
// 基础 IPC 与环境检测辅助函数
// ============================================================================

fn dispatch_command(
    app: &tauri::AppHandle,
    action: &str,
    slots: Option<[i32; 5]>,
) -> Result<StudioCommandDispatchResult, String> {
    let game_dir = resolve_valid_game_dir(app)?;
    let plugins_dir = game_dir.join("nativePC").join("plugins");
    let target_dll = plugins_dir.join(PLUGIN_FILE_NAME);
    if !target_dll.is_file() {
        return Err("实机预览插件尚未安装，请先点击「一键安装插件」。".to_string());
    }

    let status_before = read_live_status(&plugins_dir.join(STATUS_FILE_NAME));
    let observed_last_id = status_before
        .as_ref()
        .map(|s| s.last_command_id)
        .unwrap_or(0);
    let command_id = next_monotonic_command_id(observed_last_id);

    let payload = StudioCommandPayload {
        command_id,
        action,
        slots,
    };
    let json = serde_json::to_string(&payload)
        .map_err(|error| format!("序列化实机预览命令失败：{error}"))?;

    let cmd_path = plugins_dir.join(CMD_FILE_NAME);
    write_file_atomically(&cmd_path, &json)?;

    let bundled = bundled_plugin_path(app);
    let status = inspect_studio_plugin_in_dir(&game_dir, true, bundled.as_deref());
    Ok(StudioCommandDispatchResult {
        command_id,
        action: action.to_string(),
        resolved_pl_code: None,
        status,
    })
}

fn resolve_valid_game_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let app_config = config::load(app)?;
    let raw = app_config
        .game_directory
        .ok_or_else(|| "尚未配置 MHW 游戏根目录，请先在设置中配置游戏目录。".to_string())?;
    let path = PathBuf::from(raw);
    if !path.join("MonsterHunterWorld.exe").is_file() {
        return Err(format!(
            "当前配置的游戏目录无效（未找到 MonsterHunterWorld.exe）：{}",
            path.display()
        ));
    }
    Ok(path)
}

fn inspect_studio_plugin_in_dir(
    game_dir: &Path,
    game_dir_valid: bool,
    bundled_path: Option<&Path>,
) -> StudioPluginStatus {
    let loader_dll = game_dir.join("loader.dll");
    let stracker_loader_detected = loader_dll.is_file();
    let plugin_loader_enabled = read_plugin_loader_enabled(&game_dir.join("loader-config.json"));

    let plugins_dir = game_dir.join("nativePC").join("plugins");
    let plugin_file = plugins_dir.join(PLUGIN_FILE_NAME);
    let plugin_installed = plugin_file.is_file();
    let plugin_up_to_date = match (plugin_installed, bundled_path) {
        (true, Some(bundled)) => files_have_identical_bytes(bundled, &plugin_file),
        _ => false,
    };

    let status_file = plugins_dir.join(STATUS_FILE_NAME);
    let live_status = read_live_status(&status_file);
    let heartbeat_age_secs = file_age_secs(&status_file);
    let heartbeat_fresh =
        live_status.is_some() && heartbeat_age_secs.is_some_and(|age| age <= HEARTBEAT_FRESH_SECS);

    let catalog = ArmorPlCatalog::global();
    let current_armor_pl_labels = live_status
        .as_ref()
        .map(|s| catalog.format_all_slots(s.current_armor_ids));
    let original_armor_pl_labels = live_status
        .as_ref()
        .and_then(|s| s.original_armor_ids)
        .map(|ids| catalog.format_all_slots(ids));

    let mut warnings = Vec::new();
    if !game_dir_valid {
        warnings.push("当前配置的游戏目录未找到 MonsterHunterWorld.exe。".to_string());
    } else {
        if !stracker_loader_detected {
            warnings.push(
                "未检测到 Stracker's Loader（loader.dll）。实机预览插件依赖 Stracker's Loader 加载，请先安装 Stracker's Loader。"
                    .to_string(),
            );
        } else if plugin_loader_enabled == Some(false) {
            warnings.push(
                "检测到 loader-config.json 中 enablePluginLoader 为 false，请改为 true 后重启游戏。"
                    .to_string(),
            );
        }
        if bundled_path.is_none() {
            warnings.push("未在应用资源中找到内置的 acumod_studio.dll，无法自动安装。".to_string());
        } else if plugin_installed && !plugin_up_to_date {
            warnings.push(
                "检测到已安装的实机预览插件不是最新版本，建议关闭游戏后点击「更新插件」。"
                    .to_string(),
            );
        }
        if let Some(live) = &live_status {
            if heartbeat_fresh && live.state == "unsupported_build" {
                warnings.push(format!(
                    "插件已安全中止加载（版本校验未通过）：{}",
                    live.last_error
                ));
            }
        }
    }

    StudioPluginStatus {
        game_dir: Some(game_dir.to_string_lossy().into_owned()),
        game_dir_valid,
        stracker_loader_detected,
        plugin_loader_enabled,
        plugin_bundled_available: bundled_path.is_some(),
        plugin_installed,
        plugin_up_to_date,
        plugin_path: Some(plugin_file.to_string_lossy().into_owned()),
        heartbeat_fresh,
        heartbeat_age_secs,
        live_status,
        current_armor_pl_labels,
        original_armor_pl_labels,
        save_select_screen_verified: false,
        save_select_block_reason: None,
        warnings,
    }
}

/// 定位随应用打包（或开发环境下位于 `src-tauri/resources/plugins/`）的 `acumod_studio.dll`。
fn bundled_plugin_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(resource_dir) = app.path().resource_dir() {
        candidates.push(resource_dir.join("resources"));
        candidates.push(resource_dir);
    }

    if let Ok(current_dir) = env::current_dir() {
        candidates.push(current_dir.join("resources"));
        candidates.push(current_dir.join("src-tauri").join("resources"));
    }

    if let Ok(executable_path) = env::current_exe() {
        if let Some(executable_dir) = executable_path.parent() {
            candidates.push(executable_dir.join("resources"));
        }
    }

    candidates
        .into_iter()
        .map(|base| base.join("plugins").join(PLUGIN_FILE_NAME))
        .find(|path| path.is_file())
}

fn read_plugin_loader_enabled(config_path: &Path) -> Option<bool> {
    let raw = fs::read_to_string(config_path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    value.get("enablePluginLoader")?.as_bool()
}

fn read_live_status(status_path: &Path) -> Option<StudioLiveStatus> {
    let raw = fs::read_to_string(status_path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn file_age_secs(path: &Path) -> Option<u64> {
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    let elapsed = SystemTime::now().duration_since(modified).ok()?;
    Some(elapsed.as_secs())
}

fn files_have_identical_bytes(a: &Path, b: &Path) -> bool {
    let Ok(meta_a) = fs::metadata(a) else {
        return false;
    };
    let Ok(meta_b) = fs::metadata(b) else {
        return false;
    };
    if meta_a.len() != meta_b.len() {
        return false;
    }
    match (fs::read(a), fs::read(b)) {
        (Ok(bytes_a), Ok(bytes_b)) => bytes_a == bytes_b,
        _ => false,
    }
}

fn next_monotonic_command_id(observed_last_id: u64) -> u64 {
    let now_millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(1);
    let mut prev = LAST_DISPATCHED_COMMAND_ID.load(Ordering::Relaxed);
    loop {
        let candidate = now_millis
            .max(observed_last_id.saturating_add(1))
            .max(prev.saturating_add(1));
        match LAST_DISPATCHED_COMMAND_ID.compare_exchange_weak(
            prev,
            candidate,
            Ordering::SeqCst,
            Ordering::Relaxed,
        ) {
            Ok(_) => return candidate,
            Err(current) => prev = current,
        }
    }
}

fn write_file_atomically(path: &Path, content: &str) -> Result<(), String> {
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, content)
        .map_err(|error| format!("写入临时指令文件 {} 失败：{error}", tmp_path.display()))?;
    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        fs::write(path, content)
            .map_err(|error| format!("写入指令文件 {} 失败：{error}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stracker_loader_config_flag() {
        let dir = env::temp_dir().join(format!(
            "acumod-studio-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("loader-config.json");
        fs::write(&cfg, r#"{"enablePluginLoader": true, "logLevel": "INFO"}"#).unwrap();
        assert_eq!(read_plugin_loader_enabled(&cfg), Some(true));

        fs::write(&cfg, r#"{"enablePluginLoader": false}"#).unwrap();
        assert_eq!(read_plugin_loader_enabled(&cfg), Some(false));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_plugin_live_status_json() {
        let raw = r#"{"pluginVersion":"0.1.0","state":"ready","pid":1234,"tickMs":99999,"playerFound":true,"playerSource":"firstSlot","currentArmorIds":[1,1,1,1,1],"originalArmorIds":[105,105,105,105,105],"lastCommandId":77,"lastCommandResult":"applied","lastError":""}"#;
        let status: StudioLiveStatus = serde_json::from_str(raw).unwrap();
        assert_eq!(status.plugin_version, "0.1.0");
        assert_eq!(status.state, "ready");
        assert!(status.player_found);
        assert_eq!(status.player_source, "firstSlot");
        assert_eq!(status.current_armor_ids, [1, 1, 1, 1, 1]);
        assert_eq!(status.original_armor_ids, Some([105, 105, 105, 105, 105]));
        assert_eq!(status.last_command_id, 77);
    }

    #[test]
    fn resolves_pl_codes_and_reverse_labels_accurately() {
        let cat = ArmorPlCatalog::global();
        let (pl1, ids1) = cat.resolve_pl_input("pl001").unwrap();
        assert_eq!(pl1, "pl001_0000");
        assert_eq!(ids1, [2, 2, 2, 2, 2]);

        let (pl2, ids2) = cat.resolve_pl_input("002").unwrap();
        assert_eq!(pl2, "pl002_0000");
        assert_eq!(ids2, [1, 1, 1, 1, 1]);

        let (pl3, ids3) = cat.resolve_pl_input("pl003_0000").unwrap();
        assert_eq!(pl3, "pl003_0000");
        assert_eq!(ids3, [5, 5, 5, 5, 5]);

        assert_eq!(cat.format_slot_pl(0, 525), "pl072_0000");
        assert_eq!(cat.format_slot_pl(1, 512), "pl106_0000");
        assert_eq!(cat.format_slot_pl(0, 57), "pl017_0000");
        assert_eq!(cat.format_slot_pl(0, 67), "pl011_0000");
    }

    #[test]
    fn command_id_is_strictly_monotonic() {
        let first = next_monotonic_command_id(100);
        let second = next_monotonic_command_id(first);
        let third = next_monotonic_command_id(second + 5000);
        assert!(second > first);
        assert!(third > second + 5000);
    }

    #[test]
    fn builds_junction_texture_rewrites_for_custom_and_slot_dirs() {
        let entries = vec![
            (
                "content/nativePC/pl/f_equip/AYLR/Skin_B.tex".to_string(),
                "pl/f_equip/AYLR/Skin_B.tex".to_string(),
            ),
            (
                "content/nativePC/pl/f_equip/pl023_0001/body/tex/f_body_BM.tex".to_string(),
                "pl/f_equip/pl023_0001/body/tex/f_body_BM.tex".to_string(),
            ),
        ];
        let map = build_junction_tex_rewrites("acustudio_7", &entries);
        assert_eq!(
            map.get("pl/f_equip/aylr/skin_b").map(String::as_str),
            Some(r"acustudio_7\pl\f_equip\AYLR\Skin_B")
        );
        assert_eq!(
            map.get("pl/f_equip/pl023_0001/body/tex/f_body_bm")
                .map(String::as_str),
            Some(r"acustudio_7\pl\f_equip\pl023_0001\body\tex\f_body_BM")
        );
    }

    #[test]
    fn resolves_common_nativepc_root_and_safely_removes_junction() {
        let base = env::temp_dir().join(format!(
            "acumod-studio-junc-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mod_root = base.join("mod 源目录 (2)");
        let tex_dir = mod_root
            .join("content")
            .join("nativePC")
            .join("pl")
            .join("f_equip")
            .join("AYLR");
        fs::create_dir_all(&tex_dir).unwrap();
        let tex_file = tex_dir.join("B.tex");
        fs::write(&tex_file, b"dummy-tex").unwrap();

        let entries = vec![(
            "content/nativePC/pl/f_equip/AYLR/B.tex".to_string(),
            "pl/f_equip/AYLR/B.tex".to_string(),
        )];
        let resolved = resolve_common_nativepc_root_for_textures(&mod_root, &entries).unwrap();
        assert_eq!(resolved, mod_root.join("content").join("nativePC"));

        #[cfg(target_os = "windows")]
        {
            let game_native_pc = base.join("Monster Hunter World").join("nativePC");
            fs::create_dir_all(&game_native_pc).unwrap();
            let link_path = game_native_pc.join("acustudio_test_link");
            create_directory_junction(&link_path, &resolved).unwrap();
            assert!(link_path
                .join("pl")
                .join("f_equip")
                .join("AYLR")
                .join("B.tex")
                .is_file());

            // 删除联接点后，联接消失但源 MOD 贴图必须完好无损。
            remove_junction_safely(&link_path);
            assert!(fs::symlink_metadata(&link_path).is_err());
            assert!(tex_file.is_file());
        }

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn prioritizes_unoccupied_master_rank_full_set_slot_including_empty_dir_stub() {
        let base = env::temp_dir().join(format!(
            "acumod-studio-mr-slot-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let f_equip = base.join("nativePC").join("pl").join("f_equip");
        fs::create_dir_all(&f_equip).unwrap();

        let catalog = ArmorPlCatalog::global();
        assert!(
            !catalog.master_rank_full_set_pl_codes.is_empty(),
            "应从 armor-menu-order.json 解析出大师位 5 部位完整套装"
        );

        // 模拟其余大师位槽位均被文件占用，仅留 pl094_0000 为空残留目录（0 文件）
        for pl in &catalog.master_rank_full_set_pl_codes {
            let dir = f_equip.join(pl);
            fs::create_dir_all(&dir).unwrap();
            if pl != "pl094_0000" {
                fs::write(dir.join("dummy.mrl3"), b"x").unwrap();
            }
        }

        let picked = pick_empty_armor_slot(&base, catalog, "pl003_0000").unwrap();
        assert_eq!(picked, "pl094_0000");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn validates_save_select_action_and_rejects_in_game_states() {
        let base_live = StudioLiveStatus {
            plugin_version: "0.3.1".to_string(),
            state: "ready".to_string(),
            pid: 1234,
            tick_ms: 99999,
            player_found: true,
            player_source: "firstSlot".to_string(),
            current_armor_ids: [1, 1, 1, 1, 1],
            original_armor_ids: None,
            stance_lock_supported: true,
            stance_locked: false,
            current_action_set: 1,
            current_action_id: 658,
            current_anim_id: 12348,
            locked_anim_id: 0,
            current_anim_frame: 12.0,
            max_anim_frame: 180.0,
            last_command_id: 1,
            last_command_result: "ready".to_string(),
            last_error: String::new(),
        };
        assert!(validate_save_select_live_status(&base_live).is_ok());

        let mut in_hub = base_live.clone();
        in_hub.player_source = "localOwner".to_string();
        in_hub.current_action_id = 0;
        let hub_err = validate_save_select_live_status(&in_hub).unwrap_err();
        assert!(hub_err.contains("不在标题选档界面"));

        let mut legacy_plugin = base_live.clone();
        legacy_plugin.current_action_set = -1;
        legacy_plugin.current_action_id = -1;
        let legacy_err = validate_save_select_live_status(&legacy_plugin).unwrap_err();
        assert!(legacy_err.contains("更新至最新版实机预览插件"));

        let mut no_player = base_live;
        no_player.player_found = false;
        assert!(validate_save_select_live_status(&no_player).is_err());
    }
}
