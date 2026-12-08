import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** 游戏进程内 `acumod_studio.dll` 实时写入的心跳与换装状态。 */
export interface StudioLiveStatus {
  pluginVersion: string;
  state: string;
  pid: number;
  tickMs: number;
  playerFound: boolean;
  playerSource: string;
  currentArmorIds: [number, number, number, number, number];
  originalArmorIds: [number, number, number, number, number] | null;
  stanceLockSupported: boolean;
  stanceLocked: boolean;
  currentActionSet: number;
  currentActionId: number;
  currentAnimId: number;
  lockedAnimId: number;
  currentAnimFrame: number;
  maxAnimFrame: number;
  lastCommandId: number;
  lastCommandResult: string;
  lastError: string;
}

/** AcuMod 汇总的实机预览插件安装、Loader 环境与实时联机状态。 */
export interface StudioPluginStatus {
  gameDir: string | null;
  gameDirValid: boolean;
  strackerLoaderDetected: boolean;
  pluginLoaderEnabled: boolean | null;
  pluginBundledAvailable: boolean;
  pluginInstalled: boolean;
  pluginUpToDate: boolean;
  pluginPath: string | null;
  heartbeatFresh: boolean;
  heartbeatAgeSecs: number | null;
  liveStatus: StudioLiveStatus | null;
  /** 当前 5 槽位对应的 `pl` 模型编号（如 `pl072_0000`）。 */
  currentArmorPlLabels: [string, string, string, string, string] | null;
  /** 切装前原始 5 槽位对应的 `pl` 模型编号。 */
  originalArmorPlLabels: [string, string, string, string, string] | null;
  /** 是否同时通过内存动作（1:658）与右侧猎人棚拍画面双重校验（排除标题主界面与正式游戏内）。 */
  saveSelectScreenVerified: boolean;
  /** 未通过选档画面校验时的具体拦截说明。 */
  saveSelectBlockReason: string | null;
  warnings: string[];
}

/** 下发给实机预览插件的控制命令回执。 */
export interface StudioCommandDispatchResult {
  commandId: number;
  action: string;
  resolvedPlCode: string | null;
  status: StudioPluginStatus;
}

/** B2 前置诊断单张实机抓图样本。 */
export interface StudioDiagShot {
  id: string;
  label: string;
  filePath: string;
  captureMethod: string;
  width: number;
  height: number;
  nonBlackPercent: number;
  previewDataUrl: string;
}

/** 分步前置诊断单步返回结果。 */
export interface StudioDiagStepResult {
  stepId: string;
  title: string;
  passedAutoCheck: boolean;
  summary: string;
  whatToVerify: string;
  activeTempSlotPl: string | null;
  shots: StudioDiagShot[];
}

/** B2 前置诊断完整报告（测试 2 热加载/缓存、测试 3 抓图、测试 4 耗时）。 */
export interface StudioPreB2DiagReport {
  testSlotPl: string;
  resetAnchorPl: string;
  modAName: string;
  modASourcePl: string;
  modBName: string;
  modBSourcePl: string;
  diagDir: string;
  captureMethod: string;
  windowWidth: number;
  windowHeight: number;
  baselineNonBlackPercent: number;
  captureOk: boolean;
  hotLoadDiffPercent: number;
  hotLoadWorked: boolean;
  sameSlotModBDiffPercent: number;
  sameSlotReloadWorked: boolean;
  settleDiff300To800Percent: number;
  settleDiff800To1500Percent: number;
  recommendedSettleMs: number;
  shots: StudioDiagShot[];
  conclusions: string[];
}

/** 单个 MOD 已缓存的实机预览封面摘要（列表行使用 120px 3:4 缩略图）。 */
export interface StudioPreviewCoverEntry {
  modId: string;
  capturedAtMs: number;
  width: number;
  height: number;
  thumbDataUrl: string;
  filePath: string;
}

/** 单个 MOD 的高清实机立绘原图（点击灯箱按需读取 540px PNG）。 */
export interface StudioPreviewCoverFull {
  modId: string;
  capturedAtMs: number;
  width: number;
  height: number;
  filePath: string;
  fullDataUrl: string;
}

/** 批量实机封面拍摄请求参数。 */
export interface StudioBatchCaptureRequest {
  modIds: string[];
  skipExisting: boolean;
  /** 猎人现身后额外等待高清贴图与物理稳定的毫秒数（默认 1000ms）。 */
  settleDelayMs?: number;
}

/** 批量拍摄单条失败记录。 */
export interface StudioBatchCaptureFailure {
  modId: string;
  modName: string;
  reason: string;
}

/** 批量拍摄实时进度事件负载（`studio-preview-batch-progress`）。 */
export interface StudioBatchCaptureProgress {
  running: boolean;
  cancelled: boolean;
  total: number;
  completed: number;
  succeeded: number;
  skipped: number;
  failed: number;
  currentModId: string | null;
  currentModName: string | null;
  latestCover: StudioPreviewCoverEntry | null;
  lastError: string | null;
}

/** 批量实机拍摄最终汇总。 */
export interface StudioBatchCaptureSummary {
  total: number;
  succeeded: number;
  skipped: number;
  failed: number;
  cancelled: boolean;
  elapsedMs: number;
  failedItems: StudioBatchCaptureFailure[];
}

/** 查询当前实机预览插件安装状态与实时心跳。 */
export function getStudioPluginStatus(): Promise<StudioPluginStatus> {
  return invoke<StudioPluginStatus>("get_studio_plugin_status");
}

/** 一键安装或更新内置实机预览插件到游戏 `nativePC/plugins`。 */
export function installStudioPlugin(): Promise<StudioPluginStatus> {
  return invoke<StudioPluginStatus>("install_studio_plugin");
}

/** 仅卸载 AcuMod 自带的实机预览插件与通信文件。 */
export function uninstallStudioPlugin(): Promise<StudioPluginStatus> {
  return invoke<StudioPluginStatus>("uninstall_studio_plugin");
}

/** 按防具 `pl` 编号（例如 `pl003`、`pl017_0000`）下发整套外观切换指令。 */
export function sendStudioPlCommand(plCode: string): Promise<StudioCommandDispatchResult> {
  return invoke<StudioCommandDispatchResult>("send_studio_pl_command", { plCode });
}

/** 向游戏内实机预览插件发送 5 槽位防具外观切换指令（-1 表示保持原槽位）。 */
export function sendStudioArmorCommand(
  slots: [number, number, number, number, number],
): Promise<StudioCommandDispatchResult> {
  return invoke<StudioCommandDispatchResult>("send_studio_armor_command", { slots });
}

/** 通知游戏内实机预览插件还原切装前的原始外观。 */
export function restoreStudioArmor(): Promise<StudioCommandDispatchResult> {
  return invoke<StudioCommandDispatchResult>("restore_studio_armor");
}

/** 向游戏内实机预览插件发送心跳探测指令。 */
export function pingStudioPlugin(): Promise<StudioCommandDispatchResult> {
  return invoke<StudioCommandDispatchResult>("ping_studio_plugin");
}

/** 一键自动运行 B2 前置诊断（测试 2 热写入与同槽位缓存、测试 3 抓图、测试 4 加载耗时）。 */
export function runStudioPreB2Diagnostics(): Promise<StudioPreB2DiagReport> {
  return invoke<StudioPreB2DiagReport>("run_studio_pre_b2_diagnostics");
}

/** 分步诊断 · 测试 3：抓取当前 MHW 窗口画面（不写入文件、不换装）。 */
export function studioDiagStepCapture(): Promise<StudioDiagStepResult> {
  return invoke<StudioDiagStepResult>("studio_diag_step_capture");
}

/** 分步诊断 · 测试 2a：热写入空槽位并切为 MOD A（停留供肉眼确认）。 */
export function studioDiagStepHotLoad(): Promise<StudioDiagStepResult> {
  return invoke<StudioDiagStepResult>("studio_diag_step_hot_load");
}

/** 分步诊断 · 测试 2b：同槽位覆写 MOD B 并切回验证缓存行为（停留供肉眼确认）。 */
export function studioDiagStepSameSlotOverwrite(): Promise<StudioDiagStepResult> {
  return invoke<StudioDiagStepResult>("studio_diag_step_same_slot_overwrite");
}

/** 分步诊断 · 测试 4：+300ms / +800ms / +1500ms 加载稳定耗时采样。 */
export function studioDiagStepSettleTiming(): Promise<StudioDiagStepResult> {
  return invoke<StudioDiagStepResult>("studio_diag_step_settle_timing");
}

/** 分步诊断 · 清理测试槽位并还原猎人原始外观。 */
export function studioDiagStepCleanup(): Promise<StudioDiagStepResult> {
  return invoke<StudioDiagStepResult>("studio_diag_step_cleanup");
}

/** 切换游戏内正面待机站姿锁定（方案 1，需插件 v0.2.0+ 支持）。 */
export function setStudioIdleStanceLock(locked: boolean): Promise<StudioCommandDispatchResult> {
  return invoke<StudioCommandDispatchResult>("set_studio_idle_stance_lock", { locked });
}

/** 获取本地已缓存的全部 MOD 实机立绘封面缩略图。 */
export function listStudioPreviewCovers(): Promise<StudioPreviewCoverEntry[]> {
  return invoke<StudioPreviewCoverEntry[]>("list_studio_preview_covers");
}

/** 按需读取单个 MOD 的高清实机立绘原图（用于大图灯箱预览）。 */
export function getStudioPreviewCoverFull(modId: string): Promise<StudioPreviewCoverFull> {
  return invoke<StudioPreviewCoverFull>("get_studio_preview_cover_full", { modId });
}

/** 删除单个 MOD 已缓存的实机封面。 */
export function deleteStudioPreviewCover(modId: string): Promise<void> {
  return invoke<void>("delete_studio_preview_cover", { modId });
}

/** 切片 B2：为单个防具 MOD 自动实机换装、抓图裁切立绘并缓存封面。 */
export function captureModStudioPreview(
  modId: string,
  settleDelayMs?: number,
): Promise<StudioPreviewCoverEntry> {
  return invoke<StudioPreviewCoverEntry>("capture_mod_studio_preview", {
    modId,
    settleDelayMs,
  });
}

/** 切片 B3：批量为多套防具 MOD 拍摄实机封面（实时推送进度，支持随时取消并回滚）。 */
export function captureBatchModStudioPreviews(
  request: StudioBatchCaptureRequest,
): Promise<StudioBatchCaptureSummary> {
  return invoke<StudioBatchCaptureSummary>("capture_batch_mod_studio_previews", { request });
}

/** 取消正在执行的批量实机封面拍摄并触发安全回滚。 */
export function cancelStudioBatchCapture(): Promise<boolean> {
  return invoke<boolean>("cancel_studio_batch_capture");
}

/** 订阅后端实时推送的批量实机拍摄进度事件。 */
export function listenStudioBatchProgress(
  handler: (progress: StudioBatchCaptureProgress) => void,
): Promise<UnlistenFn> {
  return listen<StudioBatchCaptureProgress>("studio-preview-batch-progress", (event) => {
    handler(event.payload);
  });
}
