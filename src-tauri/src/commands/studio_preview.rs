use crate::services::studio_preview::{
    self, StudioBatchCaptureRequest, StudioBatchCaptureSummary, StudioCommandDispatchResult,
    StudioDiagStepResult, StudioPluginStatus, StudioPreB2DiagReport, StudioPreviewCoverEntry,
    StudioPreviewCoverFull,
};

/// 读取实机预览插件安装与实时联机状态。
#[tauri::command]
pub fn get_studio_plugin_status(app: tauri::AppHandle) -> Result<StudioPluginStatus, String> {
    studio_preview::get_studio_plugin_status(&app)
}

/// 一键安装或更新内置实机预览插件 `acumod_studio.dll` 到游戏 `nativePC/plugins`。
#[tauri::command]
pub fn install_studio_plugin(app: tauri::AppHandle) -> Result<StudioPluginStatus, String> {
    studio_preview::install_studio_plugin(&app)
}

/// 仅卸载 AcuMod 实机预览插件及其通信文件，不影响用户其他插件。
#[tauri::command]
pub fn uninstall_studio_plugin(app: tauri::AppHandle) -> Result<StudioPluginStatus, String> {
    studio_preview::uninstall_studio_plugin(&app)
}

/// 按防具 `pl` 编号（例如 `pl003`、`pl017_0000`）向游戏发送整套外观切换指令。
#[tauri::command]
pub fn send_studio_pl_command(
    app: tauri::AppHandle,
    pl_code: String,
) -> Result<StudioCommandDispatchResult, String> {
    studio_preview::send_studio_pl_command(&app, &pl_code)
}

/// 向游戏内实机预览插件发送实时防具换装指令（不修改存档）。
#[tauri::command]
pub fn send_studio_armor_command(
    app: tauri::AppHandle,
    slots: [i32; 5],
) -> Result<StudioCommandDispatchResult, String> {
    studio_preview::send_studio_armor_command(&app, slots)
}

/// 通知游戏内实机预览插件一键还原猎人原始外观。
#[tauri::command]
pub fn restore_studio_armor(app: tauri::AppHandle) -> Result<StudioCommandDispatchResult, String> {
    studio_preview::restore_studio_armor(&app)
}

/// 向游戏内实机预览插件发送心跳探测指令。
#[tauri::command]
pub fn ping_studio_plugin(app: tauri::AppHandle) -> Result<StudioCommandDispatchResult, String> {
    studio_preview::ping_studio_plugin(&app)
}

/// 在后台线程中一次性自动运行 B2 前置诊断（测试 2 热加载/缓存、测试 3 Win32 抓图、测试 4 加载耗时）。
#[tauri::command]
pub async fn run_studio_pre_b2_diagnostics(
    app: tauri::AppHandle,
) -> Result<StudioPreB2DiagReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_preview::run_studio_pre_b2_diagnostics(&app)
    })
    .await
    .map_err(|error| format!("前置诊断线程异常终止：{error}"))?
}

/// 分步诊断 · 测试 3：抓取当前 MHW 窗口画面（不写入文件、不换装）。
#[tauri::command]
pub async fn studio_diag_step_capture(
    app: tauri::AppHandle,
) -> Result<StudioDiagStepResult, String> {
    tauri::async_runtime::spawn_blocking(move || studio_preview::studio_diag_step_capture(&app))
        .await
        .map_err(|error| format!("测试 3 抓图线程异常：{error}"))?
}

/// 分步诊断 · 测试 2a：热写入空闲槽位并切换为 MOD A（停留供肉眼确认）。
#[tauri::command]
pub async fn studio_diag_step_hot_load(
    app: tauri::AppHandle,
) -> Result<StudioDiagStepResult, String> {
    tauri::async_runtime::spawn_blocking(move || studio_preview::studio_diag_step_hot_load(&app))
        .await
        .map_err(|error| format!("测试 2a 热加载线程异常：{error}"))?
}

/// 分步诊断 · 测试 2b：同槽位覆写 MOD B 并切回验证缓存行为（停留供肉眼确认）。
#[tauri::command]
pub async fn studio_diag_step_same_slot_overwrite(
    app: tauri::AppHandle,
) -> Result<StudioDiagStepResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_preview::studio_diag_step_same_slot_overwrite(&app)
    })
    .await
    .map_err(|error| format!("测试 2b 覆写线程异常：{error}"))?
}

/// 分步诊断 · 测试 4：对当前槽位按 +300ms / +800ms / +1500ms 连拍 3 张验证稳定耗时。
#[tauri::command]
pub async fn studio_diag_step_settle_timing(
    app: tauri::AppHandle,
) -> Result<StudioDiagStepResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_preview::studio_diag_step_settle_timing(&app)
    })
    .await
    .map_err(|error| format!("测试 4 耗时采样线程异常：{error}"))?
}

/// 分步诊断 · 清理收尾：删除新建的临时槽位并还原猎人原始外观。
#[tauri::command]
pub fn studio_diag_step_cleanup(app: tauri::AppHandle) -> Result<StudioDiagStepResult, String> {
    studio_preview::studio_diag_step_cleanup(&app)
}

/// 切换游戏内正面待机站姿锁定（方案 1：仅需插件 v0.2.0+ 支持）。
#[tauri::command]
pub fn set_studio_idle_stance_lock(
    app: tauri::AppHandle,
    locked: bool,
) -> Result<StudioCommandDispatchResult, String> {
    studio_preview::set_studio_idle_stance_lock(&app, locked)
}

/// 列出本地已拍摄缓存的全部 MOD 实机立绘封面缩略图。
#[tauri::command]
pub fn list_studio_preview_covers() -> Result<Vec<StudioPreviewCoverEntry>, String> {
    studio_preview::list_studio_preview_covers()
}

/// 按需读取单个 MOD 的高清实机立绘封面（用于大图灯箱）。
#[tauri::command]
pub fn get_studio_preview_cover_full(mod_id: String) -> Result<StudioPreviewCoverFull, String> {
    studio_preview::get_studio_preview_cover_full(&mod_id)
}

/// 删除单个 MOD 已缓存的实机立绘封面。
#[tauri::command]
pub fn delete_studio_preview_cover(mod_id: String) -> Result<(), String> {
    studio_preview::delete_studio_preview_cover(&mod_id)
}

/// 切片 B2：在后台线程中为单个防具 MOD 自动实机换装、抓图裁切立绘并缓存封面。
#[tauri::command]
pub async fn capture_mod_studio_preview(
    app: tauri::AppHandle,
    mod_id: String,
    settle_delay_ms: Option<u64>,
) -> Result<StudioPreviewCoverEntry, String> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_preview::capture_mod_studio_preview(&app, &mod_id, settle_delay_ms)
    })
    .await
    .map_err(|error| format!("单 MOD 实机拍摄线程异常终止：{error}"))?
}

/// 切片 B3：在后台线程中批量为多套防具 MOD 拍摄实机立绘封面，实时推送进度并保证取消回滚安全。
#[tauri::command]
pub async fn capture_batch_mod_studio_previews(
    app: tauri::AppHandle,
    request: StudioBatchCaptureRequest,
) -> Result<StudioBatchCaptureSummary, String> {
    tauri::async_runtime::spawn_blocking(move || {
        studio_preview::capture_batch_mod_studio_previews(&app, request)
    })
    .await
    .map_err(|error| format!("批量实机拍摄线程异常终止：{error}"))?
}

/// 中止正在执行的批量实机封面拍摄队列，触发安全回滚。
#[tauri::command]
pub fn cancel_studio_batch_capture() -> Result<bool, String> {
    studio_preview::cancel_studio_batch_capture()
}
