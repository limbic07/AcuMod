import { invoke } from "@tauri-apps/api/core";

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
