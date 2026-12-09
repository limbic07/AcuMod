import { invoke } from "@tauri-apps/api/core";

export interface ModLibraryStatus {
  softwareDataPath: string;
  modsPath: string;
  installedPath: string;
  stagingPath: string;
  importStagingPath: string;
  isReady: boolean;
  message: string;
}

export interface ModImportFilePreview {
  sourcePath: string;
  sourceRelativePath: string;
  deployRelativePath: string;
}

/** 识别到的标准内容根目录外文件或非游戏杂项，交由用户确认是否一并导入。 */
export interface ModImportExtraFile {
  sourcePath: string;
  sourceRelativePath: string;
  deployRelativePath: string;
  category: "gameRootLoader" | "unknownExtra" | "nonGameExtra" | string;
  reason: string;
  defaultSelected: boolean;
}

export interface ModImportCandidate {
  rootPath: string;
  sourceRootPath: string;
  relativePath: string;
  suggestedName: string;
  archiveChain: string[];
  requiresGameRootConfirmation: boolean;
  detectionMethod: string;
  deployRoot: string;
  fileCount: number;
}

export interface ModBranchImportSelection {
  candidateRootPath: string;
  branchName: string;
  allowGameRoot: boolean;
}

export interface ModBranchGroup {
  id: string;
  name: string;
  modIds: string[];
  createdAtUnixSeconds: number;
}

export interface ModBranchImportResult {
  group: ModBranchGroup | null;
  installResults: ModInstallResult[];
  message: string;
}

/** 统一导入会话中单个待导入文件的分类与目标路径描述。 */
export interface ImportPlanFile {
  sourcePath: string;
  sourceRelativePath: string;
  deployRelativePath: string;
  category: "nativePc" | "splCSharp" | "gameRootLoader" | "nonGameExtra" | "unknownExtra" | string;
  reason: string;
  defaultSelected: boolean;
  sizeBytes: number;
}

/** 单个 MOD 单元的分析结果（单 MOD 含 1 项，多分支/合集含多项）。 */
export interface ImportUnitPlan {
  unitId: string;
  suggestedName: string;
  relativeLabel: string;
  deployRoot: "nativePC" | "gameRoot" | "mixed" | string;
  detectionMethod: string;
  requiresGameRootConfirmation: boolean;
  nameConflictWith: string | null;
  suggestedUniqueName: string;
  duplicateContentModName: string | null;
  recognizedTargets: ModelReplacement[];
  suggestedCategoryIds: string[];
  suggestedNewCategoryNames: string[];
  files: ImportPlanFile[];
  warnings: string[];
}

/** 单个拖入/选择的压缩包或文件夹分析结果。 */
export interface ImportSourcePlan {
  sourceId: string;
  originalPath: string;
  displayName: string;
  sourceKind: "archive" | "folder" | string;
  packageKind: "single" | "variants" | "collection" | "empty" | "error" | string;
  suggestedAsBranchGroup: boolean;
  suggestedGroupName: string;
  units: ImportUnitPlan[];
  warnings: string[];
  error: string | null;
}

/** 一次统一导入会话的完整分析计划。 */
export interface ImportSessionPlan {
  sessionId: string;
  items: ImportSourcePlan[];
  warnings: string[];
}

export interface ImportSelectedFileDecision {
  sourcePath: string;
  sourceRelativePath: string;
  deployRelativePath: string;
}

export interface ImportUnitDecision {
  unitId: string;
  name: string;
  note: string;
  categoryIds: string[];
  useAutoCategories: boolean;
  allowGameRoot: boolean;
  files: ImportSelectedFileDecision[];
}

export interface ImportSourceDecision {
  sourceId: string;
  originalPath: string;
  asBranchGroup: boolean;
  groupName: string | null;
  units: ImportUnitDecision[];
}

export interface ExecuteImportSessionRequest {
  sessionId: string;
  sources: ImportSourceDecision[];
}

export interface ExecutedImportSourceResult {
  sourceId: string;
  displayName: string;
  group: ModBranchGroup | null;
  installedMods: ModInstallResult[];
}

export interface ExecuteImportSessionResult {
  sessionId: string;
  sources: ExecutedImportSourceResult[];
  installedCount: number;
  totalFileCount: number;
  warnings: string[];
  message: string;
}

export interface ModImportPreview {
  sourcePath: string;
  originalSourcePath: string;
  status: string;
  detectionMethod: string;
  deployRoot: string;
  contentRootPath: string | null;
  requiresGameRootConfirmation: boolean;
  requiresExtraFilesConfirmation: boolean;
  message: string;
  fileCount: number;
  files: ModImportFilePreview[];
  extraFiles: ModImportExtraFile[];
  candidates: ModImportCandidate[];
  warnings: string[];
}

export interface InstalledModFile {
  sourceRelativePath: string;
  deployRelativePath: string;
  libraryRelativePath: string;
}

export interface ModelReplacement {
  modelKind: string;
  subKind: string;
  modelPart: string;
  modelId: string;
  gameIds: string[];
  variantIds: string[];
  displayNames: string[];
  affectedParts: string[];
  associations: ModelAssociation[];
  matchedFiles: string[];
  recognitionSource: string;
}

export interface ModelAssociation {
  modelKind: string;
  modelId: string;
  displayNames: string[];
  matchedFiles: string[];
  recognitionSource: string;
}

export interface ModInstallResult {
  modId: string;
  name: string;
  alreadyInstalled: boolean;
  modPath: string;
  contentPath: string;
  manifestPath: string;
  fileCount: number;
  files: InstalledModFile[];
  modelReplacements: ModelReplacement[];
  message: string;
}

export interface ModArchiveImportOutcome {
  status: string;
  sourcePath: string;
  originalArchivePath: string;
  preview: ModImportPreview | null;
  installResult: ModInstallResult | null;
  message: string;
}

export interface LegacyBoxModFile {
  sourceRelativePath: string;
  fileSizeBytes: number;
}

export interface LegacyBoxDeploymentStatus {
  status: "fullyMatched" | "partiallyMatched" | "notDeployed" | "different" | "unavailable";
  totalFileCount: number;
  matchingFileCount: number;
  missingFileCount: number;
  differentFileCount: number;
}

export interface LegacyBoxMod {
  moduleId: string;
  name: string;
  boxEnabled: boolean;
  boxIndex: number | null;
  modType: string;
  installTime: string;
  installSource: string;
  modulePath: string;
  filesPath: string;
  fileCount: number;
  totalSizeBytes: number;
  files: LegacyBoxModFile[];
  deployment: LegacyBoxDeploymentStatus;
}

export interface LegacyBoxScan {
  boxPath: string;
  boxGamePath: string | null;
  isBoxGamePathValid: boolean;
  acumodGamePath: string | null;
  gamePathsMatch: boolean | null;
  mods: LegacyBoxMod[];
  warnings: string[];
  message: string;
}

export interface LegacyBoxImportItem {
  moduleId: string;
  name: string;
  status: "imported" | "alreadyInstalled" | "failed";
  modId: string | null;
  message: string;
}

export interface LegacyBoxImportResult {
  items: LegacyBoxImportItem[];
  importedCount: number;
  alreadyInstalledCount: number;
  failedCount: number;
  stateSync: ModStateSyncResult;
  message: string;
}

export interface ModStateSyncModResult {
  modId: string;
  enabled: boolean;
  partiallyOverridden: boolean;
  message: string;
}

export interface ModStateSyncResult {
  enabledModCount: number;
  partiallyOverriddenModCount: number;
  disabledModCount: number;
  mixedConflictGroupCount: number;
  mods: ModStateSyncModResult[];
  warnings: string[];
  message: string;
}

export interface InstalledModSummary {
  id: string;
  name: string;
  originalName: string;
  note: string;
  categoryIds: string[];
  categories: ModCategory[];
  modPath: string;
  contentPath: string;
  manifestPath: string;
  sourcePath: string;
  fileCount: number;
  files: InstalledModFile[];
  enabled: boolean;
  partiallyOverridden: boolean;
  deployRoot: string;
  detectionMethod: string;
  installedAtUnixSeconds: number;
  modelReplacements: ModelReplacement[];
  originalModelReplacements: ModelReplacement[];
  modelRemapCount: number;
  effectRecognition: EffectRecognitionSummary;
}

export interface EffectRecognitionSummary {
  weaponEffectFileCount: number;
  localEffectAssetCount: number;
  localEpvCount: number;
  globalEpvCount: number;
  globalWeaponKinds?: string[];
  evwpCount: number;
  sharedHitEffectCount: number;
  criticalEffectCount: number;
  guardEffectCount: number;
  bounceEffectCount: number;
}

export interface ModelRemapTarget {
  targetId: string;
  modelId: string;
  modelPaths: string[];
  gameIds: string[];
  displayNames: string[];
  affectedParts: string[];
}

export interface ModelRemapGroup {
  groupKey: string;
  modelKind: string;
  subKind: string;
  sourceModelIds: string[];
  sourceGameIds: string[];
  sourceDisplayNames: string[];
  sourceAffectedParts: string[];
  originalTargetId: string | null;
  selectedTargetId: string | null;
  allowsManualTarget: boolean;
  targets: ModelRemapTarget[];
}

export interface ModRemapDetails {
  modId: string;
  name: string;
  enabled: boolean;
  groups: ModelRemapGroup[];
  warnings: string[];
  message: string;
}

export interface ModRemapPlanFile {
  sourceDeployRelativePath: string;
  effectiveDeployRelativePath: string;
  pathChanged: boolean;
  mrl3RewriteCount: number;
  evamRewriteCount: number;
}

export interface ModRemapPlan {
  modId: string;
  name: string;
  groupKey: string;
  sourceLabel: string;
  targetId: string | null;
  targetLabel: string;
  changedFileCount: number;
  mrl3RewriteCount: number;
  evamRewriteCount: number;
  files: ModRemapPlanFile[];
  warnings: string[];
  message: string;
}

export interface ModRemapApplyResult {
  modId: string;
  name: string;
  groupKey: string;
  targetId: string | null;
  selectionCount: number;
  changedFileCount: number;
  mrl3RewriteCount: number;
  evamRewriteCount: number;
  message: string;
}

export interface InstalledModList {
  mods: InstalledModSummary[];
  warnings: string[];
  message: string;
}

export interface ModDeploymentPlanFile {
  deployRelativePath: string;
  sourcePath: string;
  targetPath: string;
  targetExists: boolean;
  targetManagedByCurrentMod: boolean;
  targetManagedByOtherMod: boolean;
  targetManagedModId: string | null;
}

export interface ModDeploymentConflict {
  modId: string;
  name: string;
  conflictFiles: string[];
}

export interface ModDeploymentPlan {
  modId: string;
  name: string;
  status: string;
  message: string;
  fileCount: number;
  files: ModDeploymentPlanFile[];
  conflicts: ModDeploymentConflict[];
  warnings: string[];
  requiresOverwriteConfirmation: boolean;
}

export interface DeployedModFile {
  deployRelativePath: string;
  deployedPath: string;
  deployedAtUnixSeconds: number;
  deploymentOrigin: "copied" | "observed";
}

export interface ModDeploymentResult {
  modId: string;
  name: string;
  enabled: boolean;
  affectedFileCount: number;
  files: DeployedModFile[];
  warnings: string[];
  message: string;
}

export interface ModDisablePlan {
  modId: string;
  name: string;
  enabled: boolean;
  fileCount: number;
  files: DeployedModFile[];
  warnings: string[];
  message: string;
}

export interface ModUninstallPlan {
  modId: string;
  name: string;
  enabled: boolean;
  deployedFileCount: number;
  libraryFileCount: number;
  deployedFiles: DeployedModFile[];
  libraryFiles: InstalledModFile[];
  warnings: string[];
  message: string;
}

export interface ModUninstallResult {
  modId: string;
  name: string;
  removedDeployedFileCount: number;
  removedLibraryFileCount: number;
  warnings: string[];
  message: string;
}

export type BatchModAction = "enable" | "disable" | "uninstall";

export interface BatchModOperationItem {
  modId: string;
  name: string;
  status: "succeeded" | "skipped" | "failed";
  affectedFileCount: number;
  warnings: string[];
  message: string;
}

export interface BatchModOperationResult {
  action: BatchModAction;
  requestedCount: number;
  succeededCount: number;
  skippedCount: number;
  failedCount: number;
  affectedFileCount: number;
  items: BatchModOperationItem[];
  warnings: string[];
  message: string;
}

export interface RestoreModPlanItem {
  modId: string;
  name: string;
  enabled: boolean;
  deployedFileCount: number;
}

export interface RestoreAllPlan {
  affectedModCount: number;
  deployedFileCount: number;
  mods: RestoreModPlanItem[];
  warnings: string[];
  message: string;
}

export interface RestoreAllResult {
  affectedModCount: number;
  removedDeployedFileCount: number;
  mods: RestoreModPlanItem[];
  warnings: string[];
  message: string;
}

export interface ModConflictParticipant {
  modId: string;
  name: string;
  enabled: boolean;
  order: number;
}

export interface SharedModelTarget {
  modelKind: string;
  subKind: string;
  modelId: string;
  displayNames: string[];
}

export interface ModConflictGroup {
  groupId: string;
  participantCount: number;
  conflictFileCount: number;
  conflictFiles: string[];
  enabledParticipantCount: number;
  participants: ModConflictParticipant[];
  sharedModelTargets: SharedModelTarget[];
}

export interface ModConflictFileEntry {
  deployRelativePath: string;
  /** 竞争该文件的全部已启用 MOD ID，已按当前全局优先级从高到低排列。 */
  participantModIds: string[];
  /** 当前优先级最高、实际胜出并生效的 MOD ID。 */
  winnerModId: string;
}

export interface ModConflictReport {
  conflictCount: number;
  conflictFileCount: number;
  groups: ModConflictGroup[];
  /** 所有涉及冲突的已启用 MOD 全局优先级顺序（索引 0 优先级最高）。 */
  globalPriorityOrder: string[];
  /** 全部发生冲突的文件明细（含竞争 MOD 列表与胜出者）。 */
  conflictFileEntries: ModConflictFileEntry[];
  warnings: string[];
  message: string;
}

export interface ModWorkspaceSnapshot {
  installedMods: InstalledModList;
  categories: ModCategoryList;
  conflictReport: ModConflictReport;
  branchGroups: ModBranchGroup[];
}

export interface ModLibraryOrderResult {
  manualModIds: string[];
  importModIds: string[];
  appliedSource: "browseOrder" | "importOrder";
  message: string;
}

export interface ModConflictMoveResult {
  groupId: string;
  modId: string;
  direction: string;
  moved: boolean;
  participantOrder: string[];
  message: string;
}

export interface ApplyConflictOrderPlan {
  groupId: string;
  conflictFileCount: number;
  applicableFileCount: number;
  enabledParticipantCount: number;
  requiresOverwriteConfirmation: boolean;
  warnings: string[];
  message: string;
}

export interface ApplyConflictOrderResult {
  groupId: string;
  appliedFileCount: number;
  skippedFileCount: number;
  warnings: string[];
  message: string;
}

export interface ApplyGlobalConflictOrderPlan {
  conflictModCount: number;
  conflictFileCount: number;
  changedFileCount: number;
  requiresOverwriteConfirmation: boolean;
  warnings: string[];
  message: string;
}

export interface ApplyGlobalConflictOrderResult {
  appliedFileCount: number;
  unchangedFileCount: number;
  warnings: string[];
  message: string;
}

export interface ModMetadataUpdateResult {
  modId: string;
  name: string;
  originalName: string;
  note: string;
  categoryIds: string[];
  categories: ModCategory[];
  message: string;
}

export interface ModMetadataPatch {
  displayName?: string;
  note?: string;
  categoryIds?: string[];
}

export interface ModCategoryAssignment {
  modId: string;
  categoryIds: string[];
}

export interface ModCategoryBatchUpdateResult {
  mods: ModMetadataUpdateResult[];
  message: string;
}

export interface ModCategory {
  id: string;
  name: string;
  parentId: string | null;
  createdAtUnixSeconds: number;
}

export interface ModCategoryList {
  categories: ModCategory[];
  message: string;
}

export interface ModCategoryDeleteResult {
  categoryId: string;
  affectedModCount: number;
  message: string;
}

export interface ModelRemapSelection {
  groupKey: string;
  targetId: string;
}

export interface ModPreset {
  id: string;
  name: string;
  enabledModIds: string[];
  conflictOrders: Record<string, string[]>;
  includeModelRemaps: boolean;
  modRemaps: Record<string, ModelRemapSelection[]>;
  isActive?: boolean;
  createdAtUnixSeconds: number;
  updatedAtUnixSeconds: number;
}

export interface ModPresetApplyPlan {
  presetId: string;
  presetName: string;
  includeModelRemaps: boolean;
  toEnableCount: number;
  toDisableCount: number;
  toRemapCount: number;
  unchangedEnabledCount: number;
  missingModCount: number;
  toEnableNames: string[];
  toDisableNames: string[];
  toRemapNames: string[];
  missingModIds: string[];
  untrackedOverwriteCount: number;
  warnings: string[];
  message: string;
}

export interface ModPresetApplyResult {
  presetId: string;
  presetName: string;
  includeModelRemaps: boolean;
  enabledCount: number;
  disabledCount: number;
  remappedCount: number;
  unchangedEnabledCount: number;
  skippedMissingCount: number;
  warnings: string[];
  message: string;
}

export function listModPresets(): Promise<ModPreset[]> {
  return invoke<ModPreset[]>("list_mod_presets");
}

export function createModPreset(
  name: string,
  includeModelRemaps: boolean,
): Promise<ModPreset> {
  return invoke<ModPreset>("create_mod_preset", { name, includeModelRemaps });
}

export function updateModPresetFromCurrent(
  presetId: string,
  includeModelRemaps?: boolean,
): Promise<ModPreset> {
  return invoke<ModPreset>("update_mod_preset_from_current", {
    presetId,
    includeModelRemaps: includeModelRemaps ?? null,
  });
}

export function renameModPreset(presetId: string, name: string): Promise<ModPreset> {
  return invoke<ModPreset>("rename_mod_preset", { presetId, name });
}

export function setModPresetIncludeRemaps(
  presetId: string,
  includeModelRemaps: boolean,
): Promise<ModPreset> {
  return invoke<ModPreset>("set_mod_preset_include_remaps", {
    presetId,
    includeModelRemaps,
  });
}

export function deleteModPreset(presetId: string): Promise<void> {
  return invoke<void>("delete_mod_preset", { presetId });
}

export function previewApplyModPreset(
  presetId: string,
  includeModelRemaps?: boolean,
): Promise<ModPresetApplyPlan> {
  return invoke<ModPresetApplyPlan>("preview_apply_mod_preset", {
    presetId,
    includeModelRemaps: includeModelRemaps ?? null,
  });
}

export function applyModPreset(
  presetId: string,
  includeModelRemaps: boolean | undefined,
  confirmOverwrite: boolean,
): Promise<ModPresetApplyResult> {
  return invoke<ModPresetApplyResult>("apply_mod_preset", {
    presetId,
    includeModelRemaps: includeModelRemaps ?? null,
    confirmOverwrite,
  });
}

export function getModLibraryStatus(): Promise<ModLibraryStatus> {
  return invoke<ModLibraryStatus>("get_mod_library_status");
}

export function listInstalledMods(): Promise<InstalledModList> {
  return invoke<InstalledModList>("list_installed_mods");
}

export function getModWorkspaceSnapshot(): Promise<ModWorkspaceSnapshot> {
  return invoke<ModWorkspaceSnapshot>("get_mod_workspace_snapshot");
}

export function refreshModWorkspaceSnapshot(): Promise<ModWorkspaceSnapshot> {
  return invoke<ModWorkspaceSnapshot>("refresh_mod_workspace_snapshot");
}

export function updateModMetadata(
  modId: string,
  patch: ModMetadataPatch,
): Promise<ModMetadataUpdateResult> {
  return invoke<ModMetadataUpdateResult>("update_mod_metadata", {
    modId,
    patch,
  });
}

export function updateModCategories(
  assignments: ModCategoryAssignment[],
): Promise<ModCategoryBatchUpdateResult> {
  return invoke<ModCategoryBatchUpdateResult>("update_mod_categories", { assignments });
}

export function listModCategories(): Promise<ModCategoryList> {
  return invoke<ModCategoryList>("list_mod_categories");
}

export function createModCategory(
  name: string,
  parentId: string | null,
): Promise<ModCategory> {
  return invoke<ModCategory>("create_mod_category", { name, parentId });
}

export function moveModLibraryItem(
  modId: string,
  targetModId: string,
  placeAfter: boolean,
): Promise<void> {
  return invoke<void>("move_mod_library_item", {
    modId,
    targetModId,
    placeAfter,
  });
}

export function moveModLibraryItems(
  modIds: string[],
  targetModIds: string[],
  placeAfter: boolean,
): Promise<void> {
  return invoke<void>("move_mod_library_items", {
    modIds,
    targetModIds,
    placeAfter,
  });
}

// 只保存完整的浏览顺序，不修改 MOD 文件、启用状态或冲突优先级。
export function replaceModLibraryOrder(modIds: string[]): Promise<ModLibraryOrderResult> {
  return invoke<ModLibraryOrderResult>("replace_mod_library_order", { modIds });
}

export function restoreModLibraryImportOrder(): Promise<ModLibraryOrderResult> {
  return invoke<ModLibraryOrderResult>("restore_mod_library_import_order");
}

export function renameModCategory(
  categoryId: string,
  name: string,
): Promise<ModCategory> {
  return invoke<ModCategory>("rename_mod_category", {
    categoryId,
    name,
  });
}

export function deleteModCategory(
  categoryId: string,
): Promise<ModCategoryDeleteResult> {
  return invoke<ModCategoryDeleteResult>("delete_mod_category", {
    categoryId,
  });
}

export function openInstalledModFolder(modId: string): Promise<void> {
  return invoke<void>("open_installed_mod_folder", {
    modId,
  });
}

export function getModRemapDetails(modId: string): Promise<ModRemapDetails> {
  return invoke<ModRemapDetails>("get_mod_remap_details", { modId });
}

export function previewModRemap(
  modId: string,
  groupKey: string,
  targetId: string | null,
): Promise<ModRemapPlan> {
  return invoke<ModRemapPlan>("preview_mod_remap", {
    modId,
    groupKey,
    targetId,
  });
}

export function applyModRemap(
  modId: string,
  groupKey: string,
  targetId: string | null,
): Promise<ModRemapApplyResult> {
  return invoke<ModRemapApplyResult>("apply_mod_remap", {
    modId,
    groupKey,
    targetId,
  });
}

export function previewModImport(
  path: string,
  allowGameRoot: boolean,
): Promise<ModImportPreview> {
  return invoke<ModImportPreview>("preview_mod_import", {
    path,
    allowGameRoot,
  });
}

/** 从本地文件夹或压缩包解包暂存目录导入 MOD，可选携带用户勾选的额外外层文件。 */
export function installModFromFolder(
  path: string,
  allowGameRoot: boolean,
  preferredName: string | null = null,
  includedExtraSourcePaths: string[] | null = null,
  originalSourcePath: string | null = null,
): Promise<ModInstallResult> {
  return invoke<ModInstallResult>("install_mod_from_folder", {
    path,
    allowGameRoot,
    preferredName,
    includedExtraSourcePaths,
    originalSourcePath,
  });
}

export function installModFromArchive(
  path: string,
  allowGameRoot: boolean,
  preferredName: string | null = null,
): Promise<ModArchiveImportOutcome> {
  return invoke<ModArchiveImportOutcome>("install_mod_from_archive", {
    path,
    allowGameRoot,
    preferredName,
  });
}

export function installModFromCandidate(
  sourcePath: string,
  candidateRootPath: string,
  originalArchivePath: string | null,
): Promise<ModInstallResult> {
  return invoke<ModInstallResult>("install_mod_from_candidate", {
    sourcePath,
    candidateRootPath,
    originalArchivePath,
  });
}

export function installModBranches(
  sourcePath: string,
  selections: ModBranchImportSelection[],
  originalSourcePath: string | null,
  groupName: string | null,
  asBranchGroup: boolean,
): Promise<ModBranchImportResult> {
  return invoke<ModBranchImportResult>("install_mod_branches", {
    sourcePath,
    selections,
    originalSourcePath,
    groupName,
    asBranchGroup,
  });
}

export function createModBranchGroup(
  name: string,
  modIds: string[],
): Promise<ModBranchGroup> {
  return invoke<ModBranchGroup>("create_mod_branch_group", { name, modIds });
}

export function renameModBranchGroup(
  groupId: string,
  name: string,
): Promise<ModBranchGroup> {
  return invoke<ModBranchGroup>("rename_mod_branch_group", { groupId, name });
}

export function removeModsFromBranchGroup(modIds: string[]): Promise<ModBranchGroup[]> {
  return invoke<ModBranchGroup[]>("remove_mods_from_branch_group", { modIds });
}

// 盒子扫描和导入分别对应 Rust 的只读核验与本地库复制，避免前端误把扫描结果当作接管状态。
export function scanLegacyBoxMods(boxPath: string): Promise<LegacyBoxScan> {
  return invoke<LegacyBoxScan>("scan_legacy_box_mods", { boxPath });
}

export function importLegacyBoxMods(
  boxPath: string,
  moduleIds: string[],
): Promise<LegacyBoxImportResult> {
  return invoke<LegacyBoxImportResult>("import_legacy_box_mods", {
    boxPath,
    moduleIds,
  });
}

// 状态同步只比较当前游戏目录并写入本地元数据，绝不会部署、覆盖或删除游戏文件。
export function refreshGameModStates(): Promise<ModStateSyncResult> {
  return invoke<ModStateSyncResult>("refresh_game_mod_states");
}

export function previewEnableMod(modId: string): Promise<ModDeploymentPlan> {
  return invoke<ModDeploymentPlan>("preview_enable_mod", {
    modId,
  });
}

export function enableMod(
  modId: string,
  confirmOverwrite: boolean,
): Promise<ModDeploymentResult> {
  return invoke<ModDeploymentResult>("enable_mod", {
    modId,
    confirmOverwrite,
  });
}

export function disableMod(modId: string): Promise<ModDeploymentResult> {
  return invoke<ModDeploymentResult>("disable_mod", {
    modId,
  });
}

// 批量操作只发起一个后台任务，Rust 会逐项复用现有启停和卸载保护逻辑。
export function batchUpdateMods(
  action: BatchModAction,
  modIds: string[],
): Promise<BatchModOperationResult> {
  return invoke<BatchModOperationResult>("batch_update_mods", {
    action,
    modIds,
  });
}

export function previewDisableMod(modId: string): Promise<ModDisablePlan> {
  return invoke<ModDisablePlan>("preview_disable_mod", {
    modId,
  });
}

export function previewUninstallMod(modId: string): Promise<ModUninstallPlan> {
  return invoke<ModUninstallPlan>("preview_uninstall_mod", {
    modId,
  });
}

export function uninstallMod(modId: string): Promise<ModUninstallResult> {
  return invoke<ModUninstallResult>("uninstall_mod", {
    modId,
  });
}

export function previewRestoreAllMods(): Promise<RestoreAllPlan> {
  return invoke<RestoreAllPlan>("preview_restore_all_mods");
}

export function restoreAllMods(): Promise<RestoreAllResult> {
  return invoke<RestoreAllResult>("restore_all_mods");
}

export function getModConflictReport(): Promise<ModConflictReport> {
  return invoke<ModConflictReport>("get_mod_conflict_report");
}

export function moveConflictParticipant(
  groupId: string,
  modId: string,
  direction: "up" | "down",
  participantOrder: string[],
): Promise<ModConflictMoveResult> {
  return invoke<ModConflictMoveResult>("move_conflict_participant", {
    groupId,
    modId,
    direction,
    participantOrder,
  });
}

export function previewApplyConflictOrder(
  groupId: string,
): Promise<ApplyConflictOrderPlan> {
  return invoke<ApplyConflictOrderPlan>("preview_apply_conflict_order", {
    groupId,
  });
}

export function applyConflictOrder(
  groupId: string,
  confirmOverwrite: boolean,
): Promise<ApplyConflictOrderResult> {
  return invoke<ApplyConflictOrderResult>("apply_conflict_order", {
    groupId,
    confirmOverwrite,
  });
}

/** 统一分析一个或多个压缩包/文件夹，返回供导入弹窗展示与编辑的完整会话计划。 */
export function analyzeImportSources(paths: string[]): Promise<ImportSessionPlan> {
  return invoke<ImportSessionPlan>("analyze_import_sources", { paths });
}

/** 按用户在导入弹窗中确认的名称、标签、备注与文件勾选执行导入，并自动清理暂存。 */
export function executeImportSession(
  request: ExecuteImportSessionRequest,
): Promise<ExecuteImportSessionResult> {
  return invoke<ExecuteImportSessionResult>("execute_import_session", { request });
}

/** 取消导入会话并清理其解包暂存目录。 */
export function cancelImportSession(sessionId: string): Promise<void> {
  return invoke<void>("cancel_import_session", { sessionId });
}

/** 预览按全局冲突 MOD 优先级增量应用后的变更文件数与覆盖风险。 */
export function previewApplyGlobalConflictOrder(
  modOrder: string[],
): Promise<ApplyGlobalConflictOrderPlan> {
  return invoke<ApplyGlobalConflictOrderPlan>("preview_apply_global_conflict_order", {
    modOrder,
  });
}

/** 保存全局冲突 MOD 优先级并增量同步归属变化的冲突文件到游戏目录。 */
export function applyGlobalConflictOrder(
  modOrder: string[],
  confirmOverwrite: boolean,
): Promise<ApplyGlobalConflictOrderResult> {
  return invoke<ApplyGlobalConflictOrderResult>("apply_global_conflict_order", {
    modOrder,
    confirmOverwrite,
  });
}
