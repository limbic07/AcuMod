use crate::services::studio_preview::{
    self, StudioCommandDispatchResult, StudioDiagStepResult, StudioPluginStatus,
    StudioPreB2DiagReport,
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
