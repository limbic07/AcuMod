<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import AppSidebar, { type WorkspaceView } from "./components/AppSidebar.vue";
import AppTopbar from "./components/AppTopbar.vue";
import AgentSettingsPanel from "./components/AgentSettingsPanel.vue";
import BranchGroupSuggestionDialog from "./components/BranchGroupSuggestionDialog.vue";
import FloatingAgentPanel from "./components/FloatingAgentPanel.vue";
import ModCategoryManager from "./components/ModCategoryManager.vue";
import ModLibraryTable from "./components/ModLibraryTable.vue";
import ModLibraryToolbar from "./components/ModLibraryToolbar.vue";
import AppearanceGalleryView from "./components/AppearanceGalleryView.vue";
import ConflictManagerView from "./components/ConflictManagerView.vue";
import ModCardDetailModal from "./components/ModCardDetailModal.vue";
import ModPresetPopover from "./components/ModPresetPopover.vue";
import OperationStatusBar from "./components/OperationStatusBar.vue";
import StudioCoverLightbox from "./components/StudioCoverLightbox.vue";
import WindowTitlebar from "./components/WindowTitlebar.vue";
import {
  cancelStudioBatchCapture,
  captureBatchModStudioPreviews,
  captureModStudioPreview,
  deleteStudioPreviewCover,
  listenStudioBatchProgress,
  listStudioPreviewCovers,
  type StudioBatchCaptureProgress,
  type StudioPreviewCoverEntry,
} from "./api/studioPreview";
import {
  buildBranchGroupSuggestions,
  type BranchGroupSuggestion,
  type BranchGroupSuggestionSelection,
} from "./domain/branchGroupSuggestions";
import {
  armorMenuOrderEntry,
  earliestArmorMenuOrder,
  type ArmorRankSection,
} from "./domain/armorMenuOrder";
import { armorTargetDisplayLabel } from "./domain/armorLabels";
import { compareNaturalText } from "./domain/textSort";
import { getAppInfo, type AppInfo } from "./api/app";
import { listenOperationProgress, type OperationProgress } from "./api/operations";
import {
  detectGameDirectory,
  getGameDirectoryStatus,
  getGameTextSettings,
  launchGameViaSteam,
  saveGameDirectory,
  saveGameTextLanguage,
  type GameDirectoryStatus,
} from "./api/game";
import {
  localizeGameText,
  localizeGameTexts,
  type GameTextLanguage,
} from "./domain/gameText";
import {
  applyModPreset,
  applyModRemap,
  applyGlobalConflictOrder,
  batchUpdateMods,
  createModBranchGroup,
  createModCategory,
  createModPreset,
  deleteModCategory,
  deleteModPreset,
  disableMod,
  enableMod,
  getModLibraryStatus,
  getModRemapDetails,
  getModWorkspaceSnapshot,
  refreshModWorkspaceSnapshot,
  installModFromArchive,
  installModBranches,
  installModFromFolder,
  importLegacyBoxMods,
  listModPresets,
  moveModLibraryItems,
  openInstalledModFolder,
  previewApplyGlobalConflictOrder,
  previewApplyModPreset,
  previewEnableMod,
  previewModImport,
  previewModRemap,
  previewRestoreAllMods,
  previewUninstallMod,
  renameModCategory,
  renameModBranchGroup,
  renameModPreset,
  removeModsFromBranchGroup,
  replaceModLibraryOrder,
  refreshGameModStates,
  restoreAllMods,
  scanLegacyBoxMods,
  setModPresetIncludeRemaps,
  uninstallMod,
  updateModCategories,
  updateModMetadata,
  updateModPresetFromCurrent,
  type BatchModAction,
  type InstalledModList,
  type InstalledModSummary,
  type LegacyBoxImportResult,
  type LegacyBoxMod,
  type LegacyBoxScan,
  type ModConflictReport,
  type ModDeploymentConflict,
  type ModImportPreview,
  type ModArchiveImportOutcome,
  type ModInstallResult,
  type ModPreset,
  type ModPresetApplyPlan,
  type ModStateSyncResult,
  type ModMetadataPatch,
  type ModRemapDetails,
  type ModelRemapGroup,
  type ModelReplacement,
  type ModCategory,
  type ModCategoryAssignment,
  type ModBranchGroup,
  type ModMetadataUpdateResult,
} from "./api/modLibrary";

const MANUAL_SLINGER_TARGET = "__manual_slinger_target__";

type ConfirmationTone = "default" | "danger";

interface ConfirmationRequest {
  title: string;
  message: string;
  details?: string[];
  conflicts?: ModDeploymentConflict[];
  confirmLabel: string;
  cancelLabel?: string;
  tone?: ConfirmationTone;
}

type DuplicateImportKind = "folder" | "archive";

type BatchArchiveImportStatus =
  | "pending"
  | "importing"
  | "needsRename"
  | "needsCandidate"
  | "needsConfirmation"
  | "imported"
  | "failed"
  | "skipped";

interface DuplicateImportRequest {
  kind: DuplicateImportKind;
  existingName: string;
}

interface BatchArchiveImportItem {
  path: string;
  status: BatchArchiveImportStatus;
  message: string;
}

const appInfo = ref<AppInfo | null>(null);
const gameStatus = ref<GameDirectoryStatus | null>(null);
const gameTextLanguage = ref<GameTextLanguage>("simplifiedChinese");
const installedModList = ref<InstalledModList | null>(null);
const importPreview = ref<ModImportPreview | null>(null);
const duplicateImportRequest = ref<DuplicateImportRequest | null>(null);
const duplicateImportName = ref("");
const duplicateImportError = ref("");
const conflictReport = ref<ModConflictReport | null>(null);
const modCategories = ref<ModCategory[]>([]);
const modBranchGroups = ref<ModBranchGroup[]>([]);
const remapDetails = ref<ModRemapDetails | null>(null);
const selectedRemapGroupKey = ref("");
const selectedRemapTargetId = ref("");
const remapTargetSearchQuery = ref("");
const remapArmorRank = ref<ArmorRankSection>("lowHighRank");
// 防具改绑目标开关：控制是否显示已被其它已启用 MOD 替换的防具模型（默认不显示，便于快速挑空闲防具）。
const showEnabledReplacedArmorTargets = ref(false);
const manualSlingerTargetId = ref("");
const remapSaveWarnings = ref<string[]>([]);
const remapError = ref("");
const isApplyingRemap = ref(false);
const manualPath = ref("");
const importPath = ref("");
const archivePath = ref("");
const legacyBoxPath = ref("");
const legacyBoxScan = ref<LegacyBoxScan | null>(null);
const legacyBoxImportResult = ref<LegacyBoxImportResult | null>(null);
const legacyBoxStateSyncResult = ref<ModStateSyncResult | null>(null);
const selectedLegacyBoxModuleIds = ref<string[]>([]);
const selectedLegacyBoxModuleId = ref("");
const candidateImportSourcePath = ref("");
const candidateOriginalSourcePath = ref<string | null>(null);
const selectedCandidateRootPaths = ref<string[]>([]);
const candidateBranchNames = ref<Record<string, string>>({});
const candidateImportMode = ref<"branchGroup" | "standalone">("branchGroup");
const candidateGroupName = ref("");
const candidateSelectionSection = ref<HTMLElement | null>(null);
const selectedExtraSourcePaths = ref<string[]>([]);
const pendingImportOriginalSourcePath = ref<string | null>(null);
const extraFilesConfirmationSection = ref<HTMLElement | null>(null);
const appError = ref("");
const gameError = ref("");
const gameTextError = ref("");
const modLibraryError = ref("");
const importError = ref("");
const archiveError = ref("");
const legacyBoxError = ref("");
const deploymentError = ref("");
const isLoadingApp = ref(false);
const isLoadingGame = ref(false);
const isSavingGameTextLanguage = ref(false);
const isLoadingModLibrary = ref(false);
const isRefreshingModViews = ref(false);
const isPreviewingImport = ref(false);
const isInstallingMod = ref(false);
const isInstallingArchive = ref(false);
const isScanningLegacyBox = ref(false);
const isImportingLegacyBox = ref(false);
const isRefreshingGameModStates = ref(false);
const activeModAction = ref("");
const activeBatchAction = ref<BatchModAction | "">("");
const batchOperationSummary = ref("");
const openingModFolderId = ref("");
const metadataSavingModId = ref("");
const metadataErrorModId = ref("");
const metadataError = ref("");
const isUpdatingBranchGroups = ref(false);
const isBranchSuggestionOpen = ref(false);
const branchGroupSuggestions = ref<BranchGroupSuggestion[]>([]);
const branchSuggestionError = ref("");
const isRestoringAll = ref(false);
const isApplyingConflict = ref(false);
const activeView = ref<WorkspaceView>("library");
const isLaunchingGame = ref(false);
const launchGameError = ref("");
const isDragActive = ref(false);
const isHandlingDrop = ref(false);
const pendingDropPaths = ref<string[]>([]);
const selectedPendingDropPaths = ref<string[]>([]);
const batchArchiveImportItems = ref<BatchArchiveImportItem[]>([]);
const activeBatchArchiveImportIndex = ref<number | null>(null);
const isBatchArchiveImporting = ref(false);
const batchArchiveImportSummary = ref("");
const dragError = ref("");
const conflictActionError = ref("");
const conflictActionMessage = ref("");
const isCategoryAction = ref(false);
const modPresets = ref<ModPreset[]>([]);
const isPresetAction = ref(false);
const presetError = ref("");
const pendingPresetPlan = ref<ModPresetApplyPlan | null>(null);
const pendingPresetIncludeRemaps = ref(false);
const isApplyingPreset = ref(false);
const isCategoryManagerOpen = ref(false);
const pendingCategoryModIds = ref<string[]>([]);
const categoryError = ref("");
const modSearchQuery = ref("");
const modCategoryFilter = ref("all");
const modStatusFilter = ref("all");
const modConflictFilter = ref("all");
type ModSortMode = "manual" | "installation" | "name" | "category" | "replacement";

const modSort = ref<ModSortMode>("installation");
const modSortDirection = ref<"asc" | "desc">("desc");
const prioritizeBranchGroups = ref(false);
const reorderingModId = ref("");
const isUpdatingModOrder = ref(false);
const confirmationRequest = ref<ConfirmationRequest | null>(null);
const confirmationCancelButton = ref<HTMLButtonElement | null>(null);
let stopDragListener: (() => void) | undefined;
let stopOperationProgressListener: (() => void) | undefined;
let isComponentUnmounted = false;
let clearOperationStatusTimer: ReturnType<typeof setTimeout> | undefined;
let resolveConfirmation: ((confirmed: boolean) => void) | undefined;
const activeOperation = ref<OperationProgress | null>(null);

function userFacingError(error: unknown) {
  const message = (error instanceof Error ? error.message : String(error)).trim();
  if (message) {
    return message;
  }
  console.error(error);
  return "操作失败，请检查输入内容、文件权限和游戏目录设置。";
}

function requestConfirmation(request: ConfirmationRequest): Promise<boolean> {
  resolveConfirmation?.(false);
  confirmationRequest.value = request;
  void nextTick(() => confirmationCancelButton.value?.focus());

  return new Promise((resolve) => {
    resolveConfirmation = resolve;
  });
}

function finishConfirmation(confirmed: boolean) {
  const resolver = resolveConfirmation;
  resolveConfirmation = undefined;
  confirmationRequest.value = null;
  resolver?.(confirmed);
}

const statusBarDefaultText = computed(() => {
  const base = `${installedMods.value.length} 个已安装 · ${enabledModCount.value} 个已启用`;
  if (
    activeView.value === "library" &&
    installedMods.value.length > 0 &&
    displayedInstalledMods.value.length !== installedMods.value.length
  ) {
    return `${base} · 筛选显示 ${displayedInstalledMods.value.length} / ${installedMods.value.length}`;
  }
  return base;
});

const statusBarNotice = computed<{ text: string; kind: "info" | "error" } | null>(() => {
  if (launchGameError.value) {
    return { text: launchGameError.value, kind: "error" };
  }
  if (deploymentError.value) {
    return { text: deploymentError.value, kind: "error" };
  }
  if (categoryError.value && !isCategoryManagerOpen.value) {
    return { text: categoryError.value, kind: "error" };
  }
  if (batchOperationSummary.value) {
    return { text: batchOperationSummary.value, kind: "info" };
  }
  return null;
});

function dismissStatusBarNotice() {
  launchGameError.value = "";
  deploymentError.value = "";
  if (!isCategoryManagerOpen.value) {
    categoryError.value = "";
  }
  batchOperationSummary.value = "";
}

const gameStatusMessage = computed(() => {
  if (!gameStatus.value) {
    return "Loading...";
  }
  if (gameStatus.value.isValid) {
    return "游戏目录可用。";
  }
  return gameStatus.value.isConfigured
    ? "已保存的游戏目录当前不可用，请重新设置。"
    : "尚未设置游戏目录。";
});

function localizedGameText(value: string) {
  return localizeGameText(value, gameTextLanguage.value);
}

const importStatusLabel = computed(() => {
  if (!importPreview.value) {
    return "未识别";
  }

  if (importPreview.value.status === "ready") {
    return importPreview.value.requiresExtraFilesConfirmation ? "待确认文件" : "可导入";
  }

  if (importPreview.value.status === "ambiguous") {
    return "多候选";
  }

  if (importPreview.value.requiresGameRootConfirmation) {
    return "需确认";
  }

  return "无效";
});

const importStatusClass = computed(() => {
  if (!importPreview.value) {
    return "neutral";
  }

  return importPreview.value.status === "ready" &&
    !importPreview.value.requiresExtraFilesConfirmation
    ? "success"
    : "warning";
});

const importHeaderMessage = computed(() => {
  const preview = importPreview.value;
  if (!preview) {
    return "可直接拖动压缩包（.zip / .7z / .rar）或文件夹到窗口任意位置安装 MOD，或在下方选择路径导入。";
  }
  if (preview.status === "ready") {
    if (preview.requiresExtraFilesConfirmation) {
      return "已识别 MOD 主体内容，并发现标准目录外的额外文件；请勾选需要一并导入的文件后确认导入。";
    }
    return "已识别 MOD 内容，可以导入本地 MOD 库。";
  }
  if (preview.status === "ambiguous") {
    return "识别到多个 MOD 版本，请选择需要导入的内容。";
  }
  if (preview.requiresGameRootConfirmation) {
    return "未识别到 nativePC 结构，请确认此 MOD 是否安装到游戏根目录。";
  }
  return "未找到可导入的 MOD 内容。";
});

function deployRootLabel(deployRoot: string) {
  return deployRoot === "nativePC"
    ? "nativePC"
    : deployRoot === "gameRoot"
      ? "游戏根目录"
      : "未确定";
}

function legacyBoxDeploymentLabel(mod: LegacyBoxMod) {
  const labels = {
    fullyMatched: "文件完全一致",
    partiallyMatched: "部分文件一致",
    notDeployed: "未检测到部署",
    different: "文件不一致",
    unavailable: "无法核验",
  } as const;
  return labels[mod.deployment.status] ?? "无法核验";
}

function legacyBoxDeploymentClass(mod: LegacyBoxMod) {
  if (mod.deployment.status === "fullyMatched") {
    return "success";
  }
  if (mod.deployment.status === "notDeployed" || mod.deployment.status === "unavailable") {
    return "neutral";
  }
  return "warning";
}

function legacyBoxRecordLabel(mod: LegacyBoxMod) {
  return mod.boxEnabled ? "盒子记录：已启用" : "盒子记录：未启用";
}

function selectAllLegacyBoxMods() {
  if (!legacyBoxScan.value) {
    return;
  }

  selectedLegacyBoxModuleIds.value = legacyBoxScan.value.mods.map((mod) => mod.moduleId);
}

function clearLegacyBoxModSelection() {
  selectedLegacyBoxModuleIds.value = [];
}

function formatFileSize(bytes: number) {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  }
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

const previewedFiles = computed(() => importPreview.value?.files.slice(0, 20) ?? []);
const selectedLegacyBoxMod = computed<LegacyBoxMod | null>(() => {
  const selectedModuleId = selectedLegacyBoxModuleId.value;
  return legacyBoxScan.value?.mods.find((mod) => mod.moduleId === selectedModuleId) ?? null;
});
const previewedLegacyBoxFiles = computed(() => selectedLegacyBoxMod.value?.files.slice(0, 80) ?? []);
const selectedLegacyBoxModCount = computed(() => selectedLegacyBoxModuleIds.value.length);
const installedMods = computed(() => installedModList.value?.mods ?? []);

function installedModName(modId: string): string {
  const mod = installedMods.value.find((candidate) => candidate.id === modId);
  if (!mod) {
    return modId;
  }
  const group = modBranchGroups.value.find((candidate) => candidate.modIds.includes(modId));
  return group ? `${group.name}（${mod.name}）` : mod.name;
}
const isOperationInProgress = computed(
  () => activeOperation.value !== null && !activeOperation.value.terminal,
);

function categoryLabel(category: ModCategory) {
  const parent = category.parentId
    ? modCategories.value.find((candidate) => candidate.id === category.parentId)
    : null;
  return parent ? `${parent.name}·${category.name}` : category.name;
}

function visibleModCategories(mod: InstalledModSummary) {
  return mod.categories.length
    ? mod.categories.map((category) => categoryLabel(category))
    : ["未分类"];
}

const availableModCategories = computed(() =>
  modCategories.value.map((category) => ({
    id: category.id,
    label: categoryLabel(category),
  })),
);

function matchesCategoryFilter(mod: InstalledModSummary) {
  if (modCategoryFilter.value === "all") {
    return true;
  }

  const selectedCategoryId = modCategoryFilter.value;
  const selectedCategoryAndChildren = new Set([
    selectedCategoryId,
    ...modCategories.value
      .filter((category) => category.parentId === selectedCategoryId)
      .map((category) => category.id),
  ]);
  return mod.categoryIds.some((categoryId) => selectedCategoryAndChildren.has(categoryId));
}

const filteredInstalledMods = computed(() => {
  const searchText = modSearchQuery.value.trim().toLocaleLowerCase();

  return installedMods.value.filter((installedMod) => {
    if (!matchesCategoryFilter(installedMod)) {
      return false;
    }

    if (modStatusFilter.value === "enabled" && !installedMod.enabled) {
      return false;
    }

    if (modStatusFilter.value === "disabled" && installedMod.enabled) {
      return false;
    }

    const hasConflict = conflictingModIds.value.has(installedMod.id);
    if (modConflictFilter.value === "conflict" && !hasConflict) {
      return false;
    }

    if (modConflictFilter.value === "normal" && hasConflict) {
      return false;
    }

    if (!searchText) {
      return true;
    }

    const searchableText = [
      installedMod.name,
      installedMod.originalName,
      installedMod.note,
      modBranchGroups.value.find((group) => group.modIds.includes(installedMod.id))?.name ?? "",
      ...visibleModCategories(installedMod),
      ...installedMod.modelReplacements.flatMap((replacement) => [
        replacement.modelKind,
        replacement.subKind,
        replacement.modelId,
        ...replacement.gameIds,
        ...replacement.displayNames,
        ...localizeGameTexts(replacement.displayNames, gameTextLanguage.value),
        ...replacement.associations.flatMap((association) => [
          association.modelId,
          ...association.displayNames,
          ...localizeGameTexts(association.displayNames, gameTextLanguage.value),
        ]),
      ]),
    ]
      .join(" ")
      .toLocaleLowerCase();
    return searchableText.includes(searchText);
  });
});
function groupModsIntoContiguousBlocks(mods: InstalledModSummary[]) {
  const groupByModId = new Map<string, string>();
  for (const group of modBranchGroups.value) {
    for (const modId of group.modIds) {
      groupByModId.set(modId, group.id);
    }
  }
  const groupedMods = new Map<string, InstalledModSummary[]>();
  for (const mod of mods) {
    const groupId = groupByModId.get(mod.id);
    if (groupId) {
      groupedMods.set(groupId, [...(groupedMods.get(groupId) ?? []), mod]);
    }
  }
  const seenGroups = new Set<string>();
  return mods.flatMap((mod) => {
    const groupId = groupByModId.get(mod.id);
    if (!groupId) {
      return [mod];
    }
    if (seenGroups.has(groupId)) {
      return [];
    }
    seenGroups.add(groupId);
    return groupedMods.get(groupId) ?? [];
  });
}

interface SortableModLibraryItem {
  groupId: string | null;
  name: string;
  categories: string;
  categoryRank: number;
  replacements: string;
  armorMenuOrder: number;
  installedAtUnixSeconds: number;
  mods: InstalledModSummary[];
}

const MOD_CATEGORY_SORT_ORDER = [
  "防具",
  "武器",
  "发型",
  "投射器",
  "随从防具",
  "随从武器",
  "猎虫",
  "挂件",
  "人物语音",
  "武器语音",
  "NPC",
  "脸型",
  "怪物",
  "噗吱猪服装",
  "插件",
  "数据修改",
];

function categorySortRank(categories: string[]) {
  return Math.min(
    ...categories.map((category) => {
      const rootCategory = category.split("·", 1)[0]?.trim() || "未分类";
      if (rootCategory === "未分类") {
        return MOD_CATEGORY_SORT_ORDER.length + 1;
      }
      const rank = MOD_CATEGORY_SORT_ORDER.indexOf(rootCategory);
      // 用户自建分类排在内置分类之后、未分类之前，并继续使用自然文字排序。
      return rank >= 0 ? rank : MOD_CATEGORY_SORT_ORDER.length;
    }),
  );
}

function sortInstalledModsForLibrary(
  sourceMods: InstalledModSummary[],
  sort: ModSortMode,
  direction: "asc" | "desc",
  branchGroupsFirst: boolean,
) {
  if (sort === "manual") {
    return groupModsIntoContiguousBlocks([...sourceMods]);
  }

  const sourceIds = new Set(sourceMods.map((mod) => mod.id));
  const groupedModIds = new Set(modBranchGroups.value.flatMap((group) => group.modIds));
  const items: SortableModLibraryItem[] = [];

  // 分支组是一级列表项。自动排序时先整理为组，避免按成员排序后把组的位置拆散。
  for (const group of modBranchGroups.value) {
    const groupIds = new Set(group.modIds);
    const visibleMembers = sourceMods.filter(
      (mod) => sourceIds.has(mod.id) && groupIds.has(mod.id),
    );
    if (!visibleMembers.length) {
      continue;
    }
    const allMembers = installedMods.value.filter((mod) => groupIds.has(mod.id));
    const categoryNames = [...new Set(allMembers.flatMap(visibleModCategories))].sort(
      compareNaturalText,
    );
    const replacements = [...new Set(allMembers.map(summarizeModReplacements).filter(Boolean))]
      .sort(compareNaturalText)
      .join("、");
    items.push({
      groupId: group.id,
      name: group.name,
      categories: categoryNames.join("、"),
      categoryRank: categorySortRank(categoryNames),
      replacements,
      armorMenuOrder: earliestArmorMenuOrder(
        allMembers.flatMap((mod) => mod.modelReplacements),
      ),
      installedAtUnixSeconds: Math.min(...allMembers.map((mod) => mod.installedAtUnixSeconds)),
      mods: visibleMembers,
    });
  }

  for (const mod of sourceMods) {
    if (groupedModIds.has(mod.id)) {
      continue;
    }
    const categoryNames = visibleModCategories(mod);
    items.push({
      groupId: null,
      name: mod.name,
      categories: categoryNames.join("、"),
      categoryRank: categorySortRank(categoryNames),
      replacements: summarizeModReplacements(mod),
      armorMenuOrder: earliestArmorMenuOrder(mod.modelReplacements),
      installedAtUnixSeconds: mod.installedAtUnixSeconds,
      mods: [mod],
    });
  }

  items.sort((left, right) => {
    // 用户可选择让分支组形成独立的顶部区域；关闭后按普通一级列表项参与排序。
    if (branchGroupsFirst && Boolean(left.groupId) !== Boolean(right.groupId)) {
      return left.groupId ? -1 : 1;
    }

    let comparison = 0;
    if (sort === "name") {
      comparison = compareNaturalText(left.name, right.name);
    } else if (sort === "category") {
      comparison =
        left.categoryRank - right.categoryRank ||
        left.armorMenuOrder - right.armorMenuOrder ||
        compareNaturalText(left.categories, right.categories) ||
        compareNaturalText(left.name, right.name);
    } else if (sort === "replacement") {
      comparison =
        compareNaturalText(left.replacements, right.replacements) ||
        compareNaturalText(left.name, right.name);
    } else {
      comparison =
        left.installedAtUnixSeconds - right.installedAtUnixSeconds ||
        compareNaturalText(left.name, right.name);
    }
    return direction === "asc" ? comparison : -comparison;
  });

  return items.flatMap((item) => item.mods);
}

const displayedInstalledMods = computed(() => {
  return sortInstalledModsForLibrary(
    filteredInstalledMods.value,
    modSort.value,
    modSortDirection.value,
    prioritizeBranchGroups.value,
  );
});
const enabledModIds = computed(() =>
  installedMods.value.filter((installedMod) => installedMod.enabled).map((installedMod) => installedMod.id),
);
const enabledModCount = computed(
  () => installedMods.value.filter((installedMod) => installedMod.enabled).length,
);
const conflictGroups = computed(() => conflictReport.value?.groups ?? []);
const conflictingModIds = computed(() => {
  const order = conflictReport.value?.globalPriorityOrder;
  if (order?.length) {
    return new Set(order);
  }
  return new Set(
    conflictGroups.value.flatMap((group) =>
      group.participants.map((participant) => participant.modId),
    ),
  );
});
const conflictPartnerNames = computed<Record<string, string[]>>(() => {
  const partnersByModId: Record<string, string[]> = {};
  const entries = conflictReport.value?.conflictFileEntries;

  if (entries?.length) {
    // 优先基于精确的冲突文件列表汇总直接对手，避免连通分量把无关 MOD 误标为冲突对手。
    for (const entry of entries) {
      for (const modId of entry.participantModIds) {
        const partners = (partnersByModId[modId] ??= []);
        for (const otherId of entry.participantModIds) {
          if (otherId !== modId) {
            const otherName = installedModName(otherId);
            if (!partners.includes(otherName)) {
              partners.push(otherName);
            }
          }
        }
      }
    }
    return partnersByModId;
  }

  for (const group of conflictGroups.value) {
    const enabledParticipants = group.participants.filter((participant) => participant.enabled);
    for (const participant of enabledParticipants) {
      const partners = (partnersByModId[participant.modId] ??= []);
      for (const otherParticipant of enabledParticipants) {
        if (
          otherParticipant.modId !== participant.modId &&
          !partners.includes(installedModName(otherParticipant.modId))
        ) {
          partners.push(installedModName(otherParticipant.modId));
        }
      }
    }
  }

  return partnersByModId;
});
const selectedRemapGroup = computed(() =>
  remapDetails.value?.groups.find((group) => group.groupKey === selectedRemapGroupKey.value),
);
const enabledReplacedArmorModelIds = computed(() => {
  const occupied = new Set<string>();
  const currentModId = remapDetails.value?.modId;
  for (const mod of installedMods.value) {
    if (!mod.enabled || mod.id === currentModId) {
      continue;
    }
    for (const replacement of mod.modelReplacements) {
      if (replacement.modelKind === "armor" && replacement.modelId) {
        occupied.add(replacement.modelId.toLowerCase());
      }
    }
  }
  return occupied;
});
const filteredRemapTargets = computed(() => {
  const group = selectedRemapGroup.value;
  if (!group) {
    return [];
  }

  let candidates = group.targets;
  if (group.modelKind === "armor") {
    const activeRank = remapArmorRank.value;
    const occupiedIds = enabledReplacedArmorModelIds.value;
    const includeOccupied = showEnabledReplacedArmorTargets.value;
    candidates = group.targets
      .filter((target) => {
        // 保留当前已选目标，避免切换位阶、占用开关或搜索后原生 select 丢失已选值。
        if (target.targetId === selectedRemapTargetId.value) {
          return true;
        }
        if (!includeOccupied && occupiedIds.has(target.modelId.toLowerCase())) {
          return false;
        }
        const entry = armorMenuOrderEntry(target.modelId);
        // 未收录在外观菜单顺序表中的特殊防具默认归入上下位末尾，确保不会无法选择。
        return entry ? entry.sectionKey === activeRank : activeRank === "lowHighRank";
      })
      .sort((left, right) => {
        const leftEntry = armorMenuOrderEntry(left.modelId);
        const rightEntry = armorMenuOrderEntry(right.modelId);
        const leftOrder = leftEntry?.menuOrder ?? Number.MAX_SAFE_INTEGER;
        const rightOrder = rightEntry?.menuOrder ?? Number.MAX_SAFE_INTEGER;
        if (leftOrder !== rightOrder) {
          return leftOrder - rightOrder;
        }
        return compareNaturalText(
          remapTargetOptionLabel(group, left.targetId),
          remapTargetOptionLabel(group, right.targetId),
        );
      });
  }

  const query = remapTargetSearchQuery.value.trim().toLocaleLowerCase();
  if (!query) {
    return candidates;
  }
  return candidates.filter((target) => {
    // 保留当前选择，避免筛选后原生 select 丢失已选值。
    if (target.targetId === selectedRemapTargetId.value) {
      return true;
    }
    const searchableText = [
      target.targetId,
      target.modelId,
      ...target.displayNames,
      ...target.displayNames.map((name) => localizedGameText(name)),
      remapTargetOptionLabel(group, target.targetId),
    ]
      .join(" ")
      .toLocaleLowerCase();
    return searchableText.includes(query);
  });
});
const visibleRemapWarnings = computed(() =>
  [...new Set([...(remapDetails.value?.warnings ?? []), ...remapSaveWarnings.value])],
);

function modelKindLabel(modelKind: string) {
  const labels: Record<string, string> = {
    weapon: "武器",
    armor: "防具",
    hair: "发型",
    palicoWeapon: "随从武器",
    palicoArmor: "随从防具",
    kinsect: "猎虫",
    pendant: "挂件",
    npc: "NPC",
    slinger: "投射器",
    voice: "人物语音",
    weaponVoice: "武器语音",
    plugin: "插件",
    face: "脸型",
    monster: "怪物",
    poogie: "噗吱猪服装",
    furniture: "家具",
    playerAccessory: "玩家附件",
    palicoAccessory: "随从附件",
  };

  return labels[modelKind] ?? modelKind;
}

function summarizeModReplacements(mod: InstalledModSummary) {
  if (!mod.modelReplacements.length) {
    return "未识别到游戏内替换目标";
  }

  const summaries = mod.modelReplacements.map((replacement) => {
    const target = summarizeModelNames(replacement);
    return `${modelKindLabel(replacement.modelKind)}：${target}`;
  });
  const visibleSummaries = summaries.slice(0, 2);
  const remainingCount = summaries.length - visibleSummaries.length;

  return remainingCount > 0
    ? `${visibleSummaries.join("；")}；另有 ${remainingCount} 项`
    : visibleSummaries.join("；");
}

function summarizeModelNames(replacement: ModelReplacement) {
  if (replacement.modelKind === "armor" && replacement.modelPart === "set") {
    return armorSetTargetLabel(replacement);
  }

  if (!replacement.displayNames.length) {
    return replacement.recognitionSource === "pathPattern"
      ? "当前 ID 表暂无名称，已按资源路径识别"
      : "已识别模型 ID，当前无可用游戏名称";
  }

  const visibleNames = localizeGameTexts(
    replacement.displayNames.slice(0, 4),
    gameTextLanguage.value,
  );
  const remainingCount = replacement.displayNames.length - visibleNames.length;
  return remainingCount > 0
    ? `${visibleNames.join("、")}，另有 ${remainingCount} 个共用模型名称`
    : visibleNames.join("、");
}

function armorSetTargetLabel(target: { displayNames: string[]; modelId: string }) {
  return armorTargetDisplayLabel(target.displayNames, target.modelId, localizedGameText);
}

async function loadAppInfo() {
  isLoadingApp.value = true;

  try {
    appInfo.value = await getAppInfo();
    appError.value = "";
  } catch (error) {
    appError.value = userFacingError(error);
  } finally {
    isLoadingApp.value = false;
  }
}

async function loadGameStatus() {
  isLoadingGame.value = true;

  try {
    const status = await getGameDirectoryStatus();
    applyGameStatus(status);
    gameError.value = "";
  } catch (error) {
    gameError.value = userFacingError(error);
  } finally {
    isLoadingGame.value = false;
  }
}

async function loadGameTextSettings() {
  try {
    gameTextLanguage.value = (await getGameTextSettings()).language;
    gameTextError.value = "";
  } catch (error) {
    gameTextError.value = userFacingError(error);
  }
}

async function updateGameTextLanguage(event: Event) {
  const language = (event.target as HTMLSelectElement).value as GameTextLanguage;
  const previousLanguage = gameTextLanguage.value;
  gameTextLanguage.value = language;
  isSavingGameTextLanguage.value = true;
  gameTextError.value = "";

  try {
    gameTextLanguage.value = (await saveGameTextLanguage(language)).language;
  } catch (error) {
    gameTextLanguage.value = previousLanguage;
    gameTextError.value = userFacingError(error);
  } finally {
    isSavingGameTextLanguage.value = false;
  }
}

async function loadModLibraryStatus() {
  isLoadingModLibrary.value = true;

  try {
    await getModLibraryStatus();
    modLibraryError.value = "";
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  } finally {
    isLoadingModLibrary.value = false;
  }
}

async function refreshModViews() {
  isRefreshingModViews.value = true;

  try {
    const snapshot = await refreshModWorkspaceSnapshot();
    installedModList.value = snapshot.installedMods;
    modCategories.value = snapshot.categories.categories;
    conflictReport.value = snapshot.conflictReport;
    modBranchGroups.value = snapshot.branchGroups;
    modLibraryError.value = "";
    categoryError.value = "";
    syncCategoryFilter();
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  } finally {
    isRefreshingModViews.value = false;
  }
}

function preserveCurrentModOrder(nextMods: InstalledModSummary[]) {
  const nextById = new Map(nextMods.map((mod) => [mod.id, mod]));
  const ordered = installedMods.value
    .map((mod) => nextById.get(mod.id))
    .filter((mod): mod is InstalledModSummary => Boolean(mod));
  const knownIds = new Set(ordered.map((mod) => mod.id));

  // 新导入项仍按后端给出的顺序补入；状态更新只替换原位置上的数据。
  return [...ordered, ...nextMods.filter((mod) => !knownIds.has(mod.id))];
}

async function loadModViewsFromSnapshot(options?: { preserveModOrder?: boolean }) {
  isRefreshingModViews.value = true;

  try {
    const snapshot = await getModWorkspaceSnapshot();
    if (options?.preserveModOrder && installedModList.value) {
      snapshot.installedMods.mods = preserveCurrentModOrder(snapshot.installedMods.mods);
    }
    installedModList.value = snapshot.installedMods;
    modCategories.value = snapshot.categories.categories;
    conflictReport.value = snapshot.conflictReport;
    modBranchGroups.value = snapshot.branchGroups;
    modLibraryError.value = "";
    categoryError.value = "";
    syncCategoryFilter();
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  } finally {
    isRefreshingModViews.value = false;
  }
}

async function handleAgentWorkspaceChanged() {
  await loadModViewsFromSnapshot({ preserveModOrder: true });
  await loadModLibraryStatus();
}

async function refreshCurrentWorkspace() {
  if (activeView.value === "settings") {
    await Promise.all([loadGameStatus(), loadGameTextSettings(), loadAppInfo()]);
    return;
  }

  if (activeView.value === "import") {
    await loadModLibraryStatus();
    return;
  }

  await refreshModViews();
}

function updateOperationStatus(progress: OperationProgress) {
  activeOperation.value = progress;

  if (!progress.terminal) {
    if (clearOperationStatusTimer) {
      clearTimeout(clearOperationStatusTimer);
      clearOperationStatusTimer = undefined;
    }
    return;
  }

  clearOperationStatusTimer = setTimeout(() => {
    if (activeOperation.value?.operationId === progress.operationId) {
      activeOperation.value = null;
    }
  }, 900);
}

function syncCategoryFilter() {
  if (
    modCategoryFilter.value !== "all" &&
    !availableModCategories.value.some((category) => category.id === modCategoryFilter.value)
  ) {
    modCategoryFilter.value = "all";
  }
}

async function saveModMetadata(
  mod: InstalledModSummary,
  patch: ModMetadataPatch,
): Promise<boolean> {
  metadataSavingModId.value = mod.id;
  metadataErrorModId.value = "";
  metadataError.value = "";

  try {
    const result = await updateModMetadata(mod.id, patch);
    applyMetadataUpdateResults([result]);
    syncCategoryFilter();
    return true;
  } catch (error) {
    metadataErrorModId.value = mod.id;
    metadataError.value = userFacingError(error);
    return false;
  } finally {
    metadataSavingModId.value = "";
  }
}

function applyMetadataUpdateResults(results: ModMetadataUpdateResult[]) {
  if (!installedModList.value) {
    return;
  }
  const resultByModId = new Map(results.map((result) => [result.modId, result]));
  installedModList.value = {
    ...installedModList.value,
    mods: installedModList.value.mods.map((installed) => {
      const result = resultByModId.get(installed.id);
      return result
        ? {
            ...installed,
            name: result.name,
            originalName: result.originalName,
            note: result.note,
            categoryIds: result.categoryIds,
            categories: result.categories,
          }
        : installed;
    }),
  };
}

async function saveModCategoryAssignments(
  assignments: ModCategoryAssignment[],
  busyId: string,
): Promise<boolean> {
  metadataSavingModId.value = busyId;
  metadataErrorModId.value = "";
  metadataError.value = "";
  categoryError.value = "";
  try {
    const result = await updateModCategories(assignments);
    applyMetadataUpdateResults(result.mods);
    syncCategoryFilter();
    return true;
  } catch (error) {
    metadataErrorModId.value = busyId;
    metadataError.value = userFacingError(error);
    categoryError.value = metadataError.value;
    return false;
  } finally {
    metadataSavingModId.value = "";
  }
}

async function updateBranchGroupCategory(
  group: ModBranchGroup,
  categoryId: string | null,
  selected: boolean,
) {
  const memberIds = new Set(group.modIds);
  const assignments = installedMods.value
    .filter((mod) => memberIds.has(mod.id))
    .map((mod) => {
      const categoryIds = new Set(categoryId === null ? [] : mod.categoryIds);
      if (categoryId !== null) {
        if (selected) {
          categoryIds.add(categoryId);
        } else {
          categoryIds.delete(categoryId);
        }
      }
      return { modId: mod.id, categoryIds: [...categoryIds] };
    });
  await saveModCategoryAssignments(assignments, group.id);
}

function openCategoryManager(mod?: InstalledModSummary) {
  pendingCategoryModIds.value = mod ? [mod.id] : [];
  categoryError.value = "";
  isCategoryManagerOpen.value = true;
}

function openCategoryManagerForBranchGroup(group: ModBranchGroup) {
  pendingCategoryModIds.value = [...group.modIds];
  categoryError.value = "";
  isCategoryManagerOpen.value = true;
}

function closeCategoryManager() {
  if (isCategoryAction.value) {
    return;
  }

  isCategoryManagerOpen.value = false;
  pendingCategoryModIds.value = [];
  categoryError.value = "";
}

async function createCategory(name: string, parentId: string | null) {
  isCategoryAction.value = true;
  categoryError.value = "";
  let shouldCloseDialog = false;

  try {
    const category = await createModCategory(name, parentId);
    modCategories.value = [...modCategories.value, category].sort((left, right) =>
      compareNaturalText(left.name, right.name),
    );
    const targetModIds = new Set(pendingCategoryModIds.value);
    const targets = installedMods.value.filter((mod) => targetModIds.has(mod.id));

    if (targets.length === 1) {
      shouldCloseDialog = await saveModMetadata(targets[0], {
        categoryIds: [...new Set([...targets[0].categoryIds, category.id])],
      });
      if (!shouldCloseDialog) {
        categoryError.value = "分类已创建，但未能应用到目标 MOD。";
      }
    } else if (targets.length > 1) {
      shouldCloseDialog = await saveModCategoryAssignments(
        targets.map((mod) => ({
          modId: mod.id,
          categoryIds: [...new Set([...mod.categoryIds, category.id])],
        })),
        "branch-group-category",
      );
      if (!shouldCloseDialog) {
        categoryError.value = "分类已创建，但未能应用到目标分支组。";
      }
    }
  } catch (error) {
    categoryError.value = userFacingError(error);
  } finally {
    isCategoryAction.value = false;
  }

  if (shouldCloseDialog) {
    closeCategoryManager();
  }
}

async function renameCategory(categoryId: string, name: string) {
  isCategoryAction.value = true;
  categoryError.value = "";

  try {
    const updated = await renameModCategory(categoryId, name);
    modCategories.value = modCategories.value.map((category) =>
      category.id === updated.id ? updated : category,
    );
    if (installedModList.value) {
      installedModList.value = {
        ...installedModList.value,
        mods: installedModList.value.mods.map((installed) => ({
          ...installed,
          categories: installed.categories.map((category) =>
            category.id === updated.id ? updated : category,
          ),
        })),
      };
    }
    syncCategoryFilter();
  } catch (error) {
    categoryError.value = userFacingError(error);
  } finally {
    isCategoryAction.value = false;
  }
}

async function deleteCategory(category: ModCategory) {
  const hasChildren = modCategories.value.some((candidate) => candidate.parentId === category.id);
  const shouldDelete = await requestConfirmation({
    title: "删除分类",
    message: hasChildren
      ? `删除“${categoryLabel(category)}”后，使用它的 MOD 将移除此分类；其子分类会保留并成为顶级分类。`
      : `删除“${categoryLabel(category)}”后，使用它的 MOD 将移除此分类。`,
    confirmLabel: "删除分类",
    tone: "danger",
  });
  if (!shouldDelete) {
    return;
  }

  isCategoryAction.value = true;
  categoryError.value = "";

  try {
    await deleteModCategory(category.id);
    modCategories.value = modCategories.value
      .filter((candidate) => candidate.id !== category.id)
      .map((candidate) =>
        candidate.parentId === category.id ? { ...candidate, parentId: null } : candidate,
      );
    if (installedModList.value) {
      installedModList.value = {
        ...installedModList.value,
        mods: installedModList.value.mods.map((installed) => ({
          ...installed,
          categoryIds: installed.categoryIds.filter((id) => id !== category.id),
          categories: installed.categories
            .filter((candidate) => candidate.id !== category.id)
            .map((candidate) =>
              candidate.parentId === category.id
                ? { ...candidate, parentId: null }
                : candidate,
            ),
        })),
      };
    }
    syncCategoryFilter();
  } catch (error) {
    categoryError.value = userFacingError(error);
  } finally {
    isCategoryAction.value = false;
  }
}

async function reorderModLibraryItem(
  modIds: string[],
  targetModIds: string[],
  placeAfter: boolean,
) {
  const sourceIds = new Set(modIds);
  if (
    reorderingModId.value ||
    !modIds.length ||
    !targetModIds.length ||
    targetModIds.some((modId) => sourceIds.has(modId))
  ) {
    return;
  }

  reorderingModId.value = modIds[0];
  try {
    await moveModLibraryItems(modIds, targetModIds, placeAfter);
    reorderInstalledModsInMemory(modIds, targetModIds, placeAfter);
    modLibraryError.value = "";
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  } finally {
    reorderingModId.value = "";
  }
}

function reorderInstalledModsInMemory(
  modIds: string[],
  targetModIds: string[],
  placeAfter: boolean,
) {
  const modList = installedModList.value;
  if (!modList) {
    return;
  }

  const sourceIds = new Set(modIds);
  const targetIds = new Set(targetModIds);
  const movedMods = modList.mods.filter((mod) => sourceIds.has(mod.id));
  const remainingMods = modList.mods.filter((mod) => !sourceIds.has(mod.id));
  const targetIndexes = remainingMods
    .map((mod, index) => (targetIds.has(mod.id) ? index : -1))
    .filter((index) => index >= 0);
  if (movedMods.length !== sourceIds.size || targetIndexes.length !== targetIds.size) {
    return;
  }
  const insertIndex = placeAfter
    ? Math.max(...targetIndexes) + 1
    : Math.min(...targetIndexes);
  remainingMods.splice(insertIndex, 0, ...movedMods);
  installedModList.value = { ...modList, mods: remainingMods };
}

function applyInstalledModOrderInMemory(modIds: string[]) {
  const modList = installedModList.value;
  if (!modList) {
    return;
  }
  const modsById = new Map(modList.mods.map((mod) => [mod.id, mod]));
  const orderedMods = modIds
    .map((modId) => modsById.get(modId))
    .filter((mod): mod is InstalledModSummary => Boolean(mod));
  if (orderedMods.length === modList.mods.length) {
    installedModList.value = { ...modList, mods: orderedMods };
  }
}

async function applyCurrentSortAsManualOrder() {
  if (modSort.value === "manual" || isUpdatingModOrder.value || !installedMods.value.length) {
    return;
  }
  isUpdatingModOrder.value = true;
  batchOperationSummary.value = "";
  try {
    // 搜索和筛选只影响可见结果；持久化时始终提交完整 MOD 库，避免遗漏隐藏项。
    const completeOrder = sortInstalledModsForLibrary(
      installedMods.value,
      modSort.value,
      modSortDirection.value,
      prioritizeBranchGroups.value,
    ).map((mod) => mod.id);
    const result = await replaceModLibraryOrder(completeOrder);
    applyInstalledModOrderInMemory(result.manualModIds);
    modSort.value = "manual";
    batchOperationSummary.value = result.message;
    modLibraryError.value = "";
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  } finally {
    isUpdatingModOrder.value = false;
  }
}

function openConflictManager() {
  conflictActionError.value = "";
  conflictActionMessage.value = "";
  activeView.value = "conflicts";
}

function selectWorkspace(view: WorkspaceView) {
  if (view === "conflicts") {
    openConflictManager();
    return;
  }

  activeView.value = view;
}

async function launchGame() {
  if (isLaunchingGame.value) {
    return;
  }

  isLaunchingGame.value = true;
  launchGameError.value = "";
  try {
    await launchGameViaSteam();
  } catch (error) {
    launchGameError.value = userFacingError(error);
  } finally {
    window.setTimeout(() => {
      isLaunchingGame.value = false;
    }, 800);
  }
}

async function runGameAction(action: () => Promise<GameDirectoryStatus>) {
  isLoadingGame.value = true;

  try {
    const status = await action();
    applyGameStatus(status);
    gameError.value = "";
  } catch (error) {
    gameError.value = userFacingError(error);
  } finally {
    isLoadingGame.value = false;
  }
}

function applyGameStatus(status: GameDirectoryStatus) {
  gameStatus.value = status;

  if (status.path) {
    manualPath.value = status.path;
  }
}

function autoDetectGameDirectory() {
  void runGameAction(detectGameDirectory);
}

function saveManualPath() {
  void runGameAction(() => saveGameDirectory(manualPath.value));
}

function selectedDialogPath(value: string | string[] | null): string | null {
  return typeof value === "string" ? value : null;
}

function selectedDialogPaths(value: string | string[] | null): string[] {
  if (typeof value === "string") return [value];
  return value ?? [];
}

async function chooseGameDirectory() {
  const selected = selectedDialogPath(
    await open({ title: "选择 Monster Hunter World 游戏目录", directory: true, multiple: false }),
  );
  if (selected) {
    manualPath.value = selected;
  }
}

async function chooseModFolder() {
  const selected = selectedDialogPath(
    await open({ title: "选择 MOD 文件夹", directory: true, multiple: false }),
  );
  if (selected) {
    importPath.value = selected;
  }
}

async function chooseModArchive() {
  const selected = selectedDialogPaths(
    await open({
      title: "选择 MOD 压缩包",
      directory: false,
      multiple: true,
      filters: [{ name: "MOD 压缩包", extensions: ["zip", "7z", "rar"] }],
    }),
  );
  if (selected.length === 1) archivePath.value = selected[0];
  if (selected.length > 1) openBatchArchiveSelection(selected);
}

async function chooseLegacyBoxDirectory() {
  const selected = selectedDialogPath(
    await open({ title: "选择狩技 MOD 盒子目录", directory: true, multiple: false }),
  );
  if (selected) {
    legacyBoxPath.value = selected;
  }
}

function importSourceDisplayName(path: string) {
  const pathParts = path.split(/[\\/]/).filter(Boolean);
  const fileName = pathParts[pathParts.length - 1] ?? "MOD 分支组";
  return fileName.replace(/\.(zip|7z|rar)$/i, "") || "MOD 分支组";
}

function isSupportedModArchive(path: string) {
  return /\.(zip|7z|rar)$/i.test(path.trim());
}

function uniqueImportPaths(paths: string[]) {
  const seen = new Set<string>();
  return paths.filter((path) => {
    const normalized = path.trim();
    const key = normalized.toLocaleLowerCase();
    if (!normalized || seen.has(key)) {
      return false;
    }
    seen.add(key);
    return true;
  });
}

function batchArchiveStatusLabel(status: BatchArchiveImportStatus) {
  const labels: Record<BatchArchiveImportStatus, string> = {
    pending: "等待导入",
    importing: "正在导入",
    needsRename: "等待重命名",
    needsCandidate: "等待选择分支",
    needsConfirmation: "等待确认文件",
    imported: "已导入",
    failed: "导入失败",
    skipped: "已跳过",
  };
  return labels[status];
}

function batchArchiveSummary(items: BatchArchiveImportItem[]) {
  const imported = items.filter((item) => item.status === "imported").length;
  const failed = items.filter((item) => item.status === "failed").length;
  const skipped = items.filter((item) => item.status === "skipped").length;
  return `批量导入完成：成功 ${imported} 个${failed ? `，失败 ${failed} 个` : ""}${skipped ? `，跳过 ${skipped} 个` : ""}。`;
}

function openBatchArchiveSelection(paths: string[]) {
  const uniquePaths = uniqueImportPaths(paths);
  if (!uniquePaths.length) {
    return;
  }
  pendingDropPaths.value = uniquePaths;
  selectedPendingDropPaths.value = [...uniquePaths];
  dragError.value = "";
}

function clearPendingDropSelection() {
  pendingDropPaths.value = [];
  selectedPendingDropPaths.value = [];
}

function activeBatchArchiveItem() {
  const index = activeBatchArchiveImportIndex.value;
  return index === null ? null : batchArchiveImportItems.value[index] ?? null;
}

function clearCandidateImportState() {
  importPreview.value = null;
  candidateImportSourcePath.value = "";
  candidateOriginalSourcePath.value = null;
  selectedCandidateRootPaths.value = [];
  candidateBranchNames.value = {};
  candidateGroupName.value = "";
  selectedExtraSourcePaths.value = [];
  pendingImportOriginalSourcePath.value = null;
}

/** 按后端建议初始化额外文件勾选状态（如加载器根目录文件默认勾选，说明/杂项默认不勾选）。 */
function syncExtraFilesSelection(preview: ModImportPreview | null) {
  selectedExtraSourcePaths.value = (preview?.extraFiles ?? [])
    .filter((file) => file.defaultSelected)
    .map((file) => file.sourcePath);
}

function extraFileCategoryLabel(category: string) {
  if (category === "gameRootLoader") return "加载器 / 根目录";
  if (category === "unknownExtra") return "外层文件";
  if (category === "nonGameExtra") return "非游戏杂项";
  return "额外文件";
}

function selectAllExtraFiles() {
  selectedExtraSourcePaths.value = (importPreview.value?.extraFiles ?? []).map(
    (file) => file.sourcePath,
  );
}

function selectRecommendedExtraFiles() {
  syncExtraFilesSelection(importPreview.value);
}

function clearExtraFilesSelection() {
  selectedExtraSourcePaths.value = [];
}

async function revealExtraFilesConfirmation(preview: ModImportPreview | null) {
  if (!preview?.requiresExtraFilesConfirmation && !preview?.requiresGameRootConfirmation) {
    return;
  }
  activeView.value = "import";
  await nextTick();
  extraFilesConfirmationSection.value?.scrollIntoView({ behavior: "smooth", block: "start" });
  extraFilesConfirmationSection.value?.focus({ preventScroll: true });
}

async function finishBatchArchiveImport() {
  const items = batchArchiveImportItems.value;
  const importedCount = items.filter((item) => item.status === "imported").length;
  const failedCount = items.filter((item) => item.status === "failed").length;
  activeBatchArchiveImportIndex.value = null;
  isBatchArchiveImporting.value = false;
  const summary = batchArchiveSummary(items);
  batchArchiveImportSummary.value = summary;
  await loadModLibraryStatus();
  await loadModViewsFromSnapshot();
  if (importedCount > 0 && failedCount === 0) {
    batchOperationSummary.value = summary;
    batchArchiveImportItems.value = [];
    archivePath.value = "";
    activeView.value = "library";
  } else if (failedCount > 0) {
    // 存在失败项时停留在导入页展示明细，便于排查具体失败原因。
    activeView.value = "import";
  }
}

async function importBatchArchive(index: number, preferredName: string | null = null) {
  const item = batchArchiveImportItems.value[index];
  if (!item) {
    return false;
  }

  activeBatchArchiveImportIndex.value = index;
  item.status = "importing";
  item.message = "正在解包并识别…";
  archivePath.value = item.path;
  isInstallingArchive.value = true;

  try {
    const outcome = await installModFromArchive(item.path, false, preferredName);
    archiveError.value = "";

    if (outcome.installResult?.alreadyInstalled && !preferredName) {
      item.status = "needsRename";
      item.message = `与“${outcome.installResult.name}”同名，等待确认新名称。`;
      requestDuplicateName("archive", outcome.installResult);
      return true;
    }

    if (outcome.status === "ambiguous" && outcome.preview?.candidates.length) {
      item.status = "needsCandidate";
      item.message = "包含多个可导入分支，等待选择。";
      importPreview.value = outcome.preview;
      candidateImportSourcePath.value = outcome.sourcePath;
      candidateOriginalSourcePath.value = outcome.originalArchivePath;
      prepareCandidateSelection(outcome.preview, outcome.originalArchivePath);
      await revealCandidateSelection(outcome.preview);
      return true;
    }

    if (outcome.status === "needsConfirmation" && outcome.preview) {
      item.status = "needsConfirmation";
      item.message = outcome.preview.requiresGameRootConfirmation
        ? "未识别到 nativePC 结构，等待确认游戏根目录导入。"
        : `检测到 ${outcome.preview.extraFiles.length} 个标准目录外文件，等待确认勾选。`;
      importPath.value = outcome.sourcePath;
      importPreview.value = outcome.preview;
      pendingImportOriginalSourcePath.value = outcome.originalArchivePath;
      syncExtraFilesSelection(outcome.preview);
      await revealExtraFilesConfirmation(outcome.preview);
      return true;
    }

    if (preferredName) {
      closeDuplicateImportDialog(true);
    }
    item.status = "imported";
    item.message = outcome.installResult?.message || outcome.message || "已导入。";
    return false;
  } catch (error) {
    item.status = "failed";
    item.message = userFacingError(error);
    return false;
  } finally {
    isInstallingArchive.value = false;
  }
}

async function continueBatchArchiveImport() {
  while (isBatchArchiveImporting.value) {
    const nextIndex = batchArchiveImportItems.value.findIndex((item) => item.status === "pending");
    if (nextIndex < 0) {
      await finishBatchArchiveImport();
      return;
    }

    const isPaused = await importBatchArchive(nextIndex);
    if (isPaused) {
      return;
    }
  }
}

function beginBatchArchiveImport() {
  const selectedPaths = uniqueImportPaths(selectedPendingDropPaths.value);
  clearPendingDropSelection();
  if (!selectedPaths.length) {
    dragError.value = "请至少勾选一个压缩包。";
    return;
  }

  batchArchiveImportItems.value = selectedPaths.map((path) => ({
    path,
    status: "pending",
    message: "等待导入。",
  }));
  batchArchiveImportSummary.value = "";
  activeBatchArchiveImportIndex.value = null;
  // 新队列不能沿用上一次压缩包留下的候选根，否则用户可能对错误来源执行分支导入。
  clearCandidateImportState();
  archiveError.value = "";
  isBatchArchiveImporting.value = true;
  // 单个压缩包拖入无需先跳导入页（仅多包批量或需选择分支时才进入导入页）。
  if (selectedPaths.length > 1) {
    activeView.value = "import";
  }
  void continueBatchArchiveImport();
}

function skipActiveBatchArchiveCandidate() {
  const item = activeBatchArchiveItem();
  if (!item || item.status !== "needsCandidate") {
    return;
  }
  item.status = "skipped";
  item.message = "已跳过：未选择压缩包内的导入分支。";
  clearCandidateImportState();
  activeBatchArchiveImportIndex.value = null;
  void continueBatchArchiveImport();
}

function skipActiveBatchArchiveConfirmation() {
  const item = activeBatchArchiveItem();
  if (!item || item.status !== "needsConfirmation") {
    return;
  }
  item.status = "skipped";
  item.message = "已跳过：未确认额外文件或根目录导入。";
  clearCandidateImportState();
  importPath.value = "";
  activeBatchArchiveImportIndex.value = null;
  void continueBatchArchiveImport();
}

function prepareCandidateSelection(preview: ModImportPreview | null, originalSourcePath: string | null) {
  const candidates = preview?.candidates ?? [];
  const baseName = importSourceDisplayName(originalSourcePath || preview?.sourcePath || "");
  selectedCandidateRootPaths.value = candidates.map((candidate) => candidate.rootPath);
  candidateBranchNames.value = Object.fromEntries(
    candidates.map((candidate, index) => {
      const rawName = (candidate.suggestedName || "").trim();
      const isRootNativePc = rawName === "主版本" || rawName.toLowerCase() === "nativepc";
      const displayName = isRootNativePc
        ? candidates.length > 1
          ? `${baseName}（主版本）`
          : baseName
        : rawName || `分支 ${index + 1}`;
      return [candidate.rootPath, displayName];
    }),
  );
  candidateImportMode.value = candidates.length > 1 ? "branchGroup" : "standalone";
  candidateGroupName.value = baseName;
}

async function revealCandidateSelection(preview: ModImportPreview | null) {
  if (!preview?.candidates.length) {
    return;
  }

  // 全局拖拽可能发生在任意工作区；候选生成后必须把用户带到实际可操作的位置。
  activeView.value = "import";
  await nextTick();
  candidateSelectionSection.value?.scrollIntoView({ behavior: "smooth", block: "start" });
  candidateSelectionSection.value?.focus({ preventScroll: true });
}

async function previewImportPath(allowGameRoot = false, preserveOriginalSource = false) {
  isPreviewingImport.value = true;

  try {
    if (!preserveOriginalSource) {
      pendingImportOriginalSourcePath.value = null;
    }
    const preview = await previewModImport(importPath.value, allowGameRoot);
    importPreview.value = preview;
    candidateImportSourcePath.value = preview.status === "ambiguous" ? preview.sourcePath : "";
    candidateOriginalSourcePath.value =
      preview.status === "ambiguous" ? preview.originalSourcePath : null;
    prepareCandidateSelection(preview, preview.originalSourcePath);
    syncExtraFilesSelection(preview);
    await revealCandidateSelection(preview);
    importError.value = "";

    if (preview.requiresGameRootConfirmation) {
      const shouldUseGameRoot = await requestConfirmation({
        title: "确认游戏根目录导入",
        message: "未识别到 nativePC 或常见 nativePC 内部目录。这个 MOD 可能需要安装到游戏根目录。",
        confirmLabel: "继续识别",
      });

      if (shouldUseGameRoot) {
        await previewImportPath(true, preserveOriginalSource);
      }
    }
  } catch (error) {
    importError.value = userFacingError(error);
  } finally {
    isPreviewingImport.value = false;
  }
}

function runImportPreview() {
  void previewImportPath(false, false);
}

function confirmGameRootPreview() {
  // 来自压缩包解包暂存目录的二次确认必须保留原压缩包路径，以便命名与清理暂存目录。
  void previewImportPath(true, pendingImportOriginalSourcePath.value !== null);
}

function requestDuplicateName(kind: DuplicateImportKind, existing: ModInstallResult) {
  duplicateImportRequest.value = { kind, existingName: existing.name };
  duplicateImportName.value = `${existing.name}（副本）`;
  duplicateImportError.value = "";
}

function closeDuplicateImportDialog(force = false) {
  if ((isInstallingMod.value || isInstallingArchive.value) && !force) return;
  if (!force && duplicateImportRequest.value?.kind === "archive") {
    const item = activeBatchArchiveItem();
    if (item?.status === "needsRename") {
      item.status = "skipped";
      item.message = "已跳过：同名 MOD 未确认新名称。";
      activeBatchArchiveImportIndex.value = null;
      duplicateImportRequest.value = null;
      duplicateImportName.value = "";
      duplicateImportError.value = "";
      void continueBatchArchiveImport();
      return;
    }
  }
  duplicateImportRequest.value = null;
  duplicateImportName.value = "";
  duplicateImportError.value = "";
}

async function confirmDuplicateImport() {
  const request = duplicateImportRequest.value;
  const name = duplicateImportName.value.trim();
  if (!request) return;
  if (!name) {
    duplicateImportError.value = "请输入新的 MOD 名称。";
    return;
  }
  if (name === request.existingName) {
    duplicateImportError.value = "新名称不能与已导入 MOD 相同。";
    return;
  }
  duplicateImportError.value = "";
  if (request.kind === "folder") {
    await installPreviewedMod(name);
  } else {
    const batchIndex = activeBatchArchiveImportIndex.value;
    if (batchIndex !== null && activeBatchArchiveItem()?.status === "needsRename") {
      const isPaused = await importBatchArchive(batchIndex, name);
      if (!isPaused) {
        activeBatchArchiveImportIndex.value = null;
        void continueBatchArchiveImport();
      }
      return;
    }
    await installArchive(name);
  }
}

async function installPreviewedMod(preferredName: string | null = null) {
  if (!importPreview.value || importPreview.value.status !== "ready") {
    return;
  }

  isInstallingMod.value = true;
  const extraTotal = importPreview.value.extraFiles.length;
  const includedExtras = extraTotal > 0 ? [...selectedExtraSourcePaths.value] : null;
  const originalSource = pendingImportOriginalSourcePath.value;
  const batchItem = activeBatchArchiveItem();
  const isBatchConfirmation = batchItem?.status === "needsConfirmation";

  try {
    const allowGameRoot = importPreview.value.deployRoot === "gameRoot";
    const installed = await installModFromFolder(
      importPath.value,
      allowGameRoot,
      preferredName,
      includedExtras,
      originalSource,
    );
    if (installed.alreadyInstalled && !preferredName) {
      requestDuplicateName("folder", installed);
      return;
    }
    if (preferredName) closeDuplicateImportDialog(true);
    const extraIncludedCount = includedExtras?.length ?? 0;
    const extraSkippedCount = Math.max(0, extraTotal - extraIncludedCount);
    const extraSummary =
      extraTotal > 0
        ? `，已包含 ${extraIncludedCount} 个额外文件${extraSkippedCount > 0 ? `，未导入 ${extraSkippedCount} 个` : ""}`
        : "";
    importError.value = "";
    importPreview.value = null;
    importPath.value = "";
    selectedExtraSourcePaths.value = [];
    pendingImportOriginalSourcePath.value = null;

    if (isBatchConfirmation && batchItem) {
      batchItem.status = "imported";
      batchItem.message = `已导入（共 ${installed.fileCount} 个文件${extraSummary}）。`;
      activeBatchArchiveImportIndex.value = null;
      void continueBatchArchiveImport();
      return;
    }

    await loadModLibraryStatus();
    await loadModViewsFromSnapshot();
    batchOperationSummary.value = `已导入「${installed.name}」（共 ${installed.fileCount} 个文件${extraSummary}）。`;
    activeView.value = "library";
  } catch (error) {
    importError.value = userFacingError(error);
  } finally {
    isInstallingMod.value = false;
  }
}

function submitPreviewedMod() {
  void installPreviewedMod();
}

async function installArchive(preferredName: string | null = null) {
  isInstallingArchive.value = true;

  try {
    const outcome = await installModFromArchive(archivePath.value, false, preferredName);
    if (outcome.installResult?.alreadyInstalled && !preferredName) {
      requestDuplicateName("archive", outcome.installResult);
      return;
    }
    if (preferredName) closeDuplicateImportDialog(true);
    await applyArchiveImportOutcome(outcome);
  } catch (error) {
    archiveError.value = userFacingError(error);
  } finally {
    isInstallingArchive.value = false;
  }
}

function submitArchiveImport() {
  void installArchive();
}

async function applyArchiveImportOutcome(outcome: ModArchiveImportOutcome) {
  archiveError.value = "";
  importPreview.value = outcome.preview;
  candidateImportSourcePath.value = outcome.status === "ambiguous" ? outcome.sourcePath : "";
  candidateOriginalSourcePath.value =
    outcome.status === "ambiguous" ? outcome.originalArchivePath : null;
  prepareCandidateSelection(outcome.preview, outcome.originalArchivePath);
  if (outcome.status === "needsConfirmation" && outcome.preview) {
    importPath.value = outcome.sourcePath;
    pendingImportOriginalSourcePath.value = outcome.originalArchivePath;
    syncExtraFilesSelection(outcome.preview);
    await revealExtraFilesConfirmation(outcome.preview);
    return;
  }
  pendingImportOriginalSourcePath.value = null;
  syncExtraFilesSelection(outcome.preview);
  await revealCandidateSelection(outcome.preview);
  await loadModLibraryStatus();
  await loadModViewsFromSnapshot();
  if (outcome.status !== "ambiguous" && outcome.installResult) {
    archivePath.value = "";
    importPreview.value = null;
    batchOperationSummary.value = `已导入「${outcome.installResult.name}」（共 ${outcome.installResult.fileCount} 个文件）。`;
    activeView.value = "library";
  }
}

async function installSelectedCandidate() {
  if (!candidateImportSourcePath.value || !selectedCandidateRootPaths.value.length) {
    return;
  }

  const selectedRootPaths = new Set(selectedCandidateRootPaths.value);
  const selectedCandidates = (importPreview.value?.candidates ?? []).filter((candidate) =>
    selectedRootPaths.has(candidate.rootPath),
  );
  const gameRootCandidates = selectedCandidates.filter(
    (candidate) => candidate.requiresGameRootConfirmation,
  );
  if (gameRootCandidates.length) {
    const shouldContinue = await requestConfirmation({
      title: "确认游戏根目录分支",
      message: `所选分支中有 ${gameRootCandidates.length} 个未识别到 nativePC 或常见内部目录，将按游戏根目录相对路径导入。`,
      details: gameRootCandidates.map(
        (candidate) => candidateBranchNames.value[candidate.rootPath] || candidate.relativePath,
      ),
      confirmLabel: "确认导入",
    });
    if (!shouldContinue) {
      return;
    }
  }

  isInstallingMod.value = true;
  const batchIndex = activeBatchArchiveImportIndex.value;
  let completedBatchCandidate = false;

  try {
    const result = await installModBranches(
      candidateImportSourcePath.value,
      selectedCandidateRootPaths.value.map((candidateRootPath) => ({
        candidateRootPath,
        branchName: candidateBranchNames.value[candidateRootPath]?.trim() || "未命名分支",
        allowGameRoot: gameRootCandidates.some(
          (candidate) => candidate.rootPath === candidateRootPath,
        ),
      })),
      candidateOriginalSourcePath.value,
      candidateImportMode.value === "branchGroup" ? candidateGroupName.value : null,
      candidateImportMode.value === "branchGroup",
    );
    importError.value = "";
    archiveError.value = "";
    clearCandidateImportState();
    if (batchIndex !== null) {
      const item = batchArchiveImportItems.value[batchIndex];
      if (item?.status === "needsCandidate") {
        item.status = "imported";
        item.message = `已导入 ${result.installResults.length} 个所选分支。`;
        activeBatchArchiveImportIndex.value = null;
        completedBatchCandidate = true;
      }
    }
    await loadModViewsFromSnapshot();
    await loadModLibraryStatus();
    if (!completedBatchCandidate) {
      batchOperationSummary.value = `已导入 ${result.installResults.length} 个所选分支。`;
      activeView.value = "library";
    }
  } catch (error) {
    importError.value = userFacingError(error);
  } finally {
    isInstallingMod.value = false;
  }

  if (completedBatchCandidate && isBatchArchiveImporting.value) {
    void continueBatchArchiveImport();
  }
}

async function createBranchGroupFromMods(mods: InstalledModSummary[]) {
  if (mods.length < 2) {
    return;
  }
  isUpdatingBranchGroups.value = true;
  try {
    const modIds = mods.map((mod) => mod.id);
    const group = await createModBranchGroup(`${mods[0].name} 分支组`, modIds);
    mergeCreatedBranchGroup(group);
    deploymentError.value = "";
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    isUpdatingBranchGroups.value = false;
  }
}

function mergeCreatedBranchGroup(group: ModBranchGroup) {
  const selectedIds = new Set(group.modIds);
  modBranchGroups.value = [
    ...modBranchGroups.value
      .map((existing) => ({
        ...existing,
        modIds: existing.modIds.filter((modId) => !selectedIds.has(modId)),
      }))
      .filter((existing) => existing.modIds.length >= 2),
    group,
  ];
}

function findBranchGroupSuggestions() {
  branchGroupSuggestions.value = buildBranchGroupSuggestions(
    installedMods.value,
    modBranchGroups.value,
    conflictGroups.value,
  );
  branchSuggestionError.value = "";
  isBranchSuggestionOpen.value = true;
}

function closeBranchSuggestionDialog() {
  if (isUpdatingBranchGroups.value) {
    return;
  }
  isBranchSuggestionOpen.value = false;
  branchSuggestionError.value = "";
}

async function createSuggestedBranchGroups(
  selections: BranchGroupSuggestionSelection[],
) {
  if (!selections.length || isUpdatingBranchGroups.value) {
    return;
  }

  isUpdatingBranchGroups.value = true;
  branchSuggestionError.value = "";
  let createdCount = 0;
  try {
    // 候选组互不重叠，逐组复用现有命令，确保每次写入都经过 Rust 成员校验和快照更新。
    for (const selection of selections) {
      const group = await createModBranchGroup(selection.name, selection.modIds);
      mergeCreatedBranchGroup(group);
      createdCount += 1;
    }
    batchOperationSummary.value = `已创建 ${createdCount} 个 MOD 分支组。`;
    isBranchSuggestionOpen.value = false;
  } catch (error) {
    branchSuggestionError.value = userFacingError(error);
    branchGroupSuggestions.value = buildBranchGroupSuggestions(
      installedMods.value,
      modBranchGroups.value,
      conflictGroups.value,
    );
  } finally {
    isUpdatingBranchGroups.value = false;
  }
}

async function renameBranchGroup(group: ModBranchGroup, name: string) {
  isUpdatingBranchGroups.value = true;
  try {
    const updated = await renameModBranchGroup(group.id, name);
    modBranchGroups.value = modBranchGroups.value.map((candidate) =>
      candidate.id === updated.id ? updated : candidate,
    );
    deploymentError.value = "";
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    isUpdatingBranchGroups.value = false;
  }
}

async function ungroupInstalledMods(mods: InstalledModSummary[]) {
  if (!mods.length) {
    return;
  }
  isUpdatingBranchGroups.value = true;
  try {
    modBranchGroups.value = await removeModsFromBranchGroup(mods.map((mod) => mod.id));
    deploymentError.value = "";
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    isUpdatingBranchGroups.value = false;
  }
}

async function scanLegacyBox() {
  isScanningLegacyBox.value = true;

  try {
    // 盒子扫描只读取其配置、info.xml 和文件内容；实际部署状态不能直接改变 Acumod 的启用状态。
    const scan = await scanLegacyBoxMods(legacyBoxPath.value);
    legacyBoxScan.value = scan;
    legacyBoxImportResult.value = null;
    legacyBoxStateSyncResult.value = null;
    // 盒子目录中的每个模块都已有完整 files 内容，因此默认全部导入；启用状态由导入后的实际文件检测决定。
    selectedLegacyBoxModuleIds.value = scan.mods.map((mod) => mod.moduleId);
    selectedLegacyBoxModuleId.value = scan.mods[0]?.moduleId ?? "";
    legacyBoxError.value = "";
  } catch (error) {
    legacyBoxError.value = userFacingError(error);
  } finally {
    isScanningLegacyBox.value = false;
  }
}

async function importSelectedLegacyBoxMods() {
  if (!legacyBoxScan.value || !selectedLegacyBoxModuleIds.value.length) {
    return;
  }

  isImportingLegacyBox.value = true;
  try {
    // Rust 会在复制和内容关联后自动完成只读状态检测；前端不推断启用状态。
    const result = await importLegacyBoxMods(
      legacyBoxScan.value.boxPath,
      selectedLegacyBoxModuleIds.value,
    );
    legacyBoxImportResult.value = result;
    legacyBoxStateSyncResult.value = result.stateSync;
    legacyBoxError.value = "";
    await loadModLibraryStatus();
    await loadModViewsFromSnapshot();
    if (result.importedCount > 0 && result.failedCount === 0) {
      batchOperationSummary.value = result.message;
      activeView.value = "library";
    }
  } catch (error) {
    legacyBoxError.value = userFacingError(error);
  } finally {
    isImportingLegacyBox.value = false;
  }
}

async function refreshLegacyBoxGameModStates() {
  isRefreshingGameModStates.value = true;
  try {
    // 手动检测复用同一条 Rust 状态同步链路，不会复制、覆盖或删除游戏目录文件。
    legacyBoxStateSyncResult.value = await refreshGameModStates();
    legacyBoxError.value = "";
    await loadModViewsFromSnapshot();
  } catch (error) {
    legacyBoxError.value = userFacingError(error);
  } finally {
    isRefreshingGameModStates.value = false;
  }
}

function handleDroppedPaths(paths: string[]) {
  isDragActive.value = false;
  dragError.value = "";

  const uniquePaths = uniqueImportPaths(paths);
  if (!uniquePaths.length) return;
  if (uniquePaths.length > 1 && uniquePaths.some((path) => !isSupportedModArchive(path))) {
    dragError.value = "批量拖入仅支持 .zip、.7z、.rar 压缩包；文件夹请单独拖入。";
    return;
  }
  openBatchArchiveSelection(uniquePaths);
}

function cancelDroppedImport() {
  clearPendingDropSelection();
}

async function confirmDroppedImport() {
  const selectedPaths = uniqueImportPaths(selectedPendingDropPaths.value);
  if (!selectedPaths.length) {
    dragError.value = "请至少勾选一个文件或文件夹。";
    return;
  }

  if (selectedPaths.length > 1 || isSupportedModArchive(selectedPaths[0])) {
    if (selectedPaths.some((path) => !isSupportedModArchive(path))) {
      dragError.value = "批量导入仅支持 .zip、.7z、.rar 压缩包。";
      return;
    }
    beginBatchArchiveImport();
    return;
  }

  const droppedPath = selectedPaths[0];
  clearPendingDropSelection();

  isHandlingDrop.value = true;

  try {
    importPath.value = droppedPath;
    await previewImportPath(false, false);
    if (
      importPreview.value?.status === "ready" &&
      !importPreview.value.requiresExtraFilesConfirmation
    ) {
      await installPreviewedMod();
    } else if (
      importPreview.value?.requiresExtraFilesConfirmation ||
      importPreview.value?.requiresGameRootConfirmation
    ) {
      await revealExtraFilesConfirmation(importPreview.value);
    }
  } catch (error) {
    dragError.value = userFacingError(error);
  } finally {
    isHandlingDrop.value = false;
  }
}

async function enableInstalledMod(mod: InstalledModSummary) {
  activeModAction.value = mod.id;
  batchOperationSummary.value = "";

  try {
    deploymentError.value = "";
    const plan = await previewEnableMod(mod.id);
    if (plan.requiresOverwriteConfirmation) {
      const shouldOverwrite = await requestConfirmation({
        title: "确认覆盖未纳管的游戏目录文件",
        message: `启用“${mod.name}”会覆盖游戏目录中并非由 Acumod 记录的文件；覆盖后无法自动恢复原文件。`,
        details: plan.warnings.slice(0, 12),
        confirmLabel: "确认覆盖并启用",
        cancelLabel: "暂不启用",
        tone: "danger",
      });
      if (!shouldOverwrite) {
        return;
      }
    }
    if (plan.conflicts.length) {
      const conflictFileCount = new Set(
        plan.conflicts.flatMap((conflict) => conflict.conflictFiles),
      ).size;
      const shouldEnable = await requestConfirmation({
        title: "确认启用冲突 MOD",
        message: `“${mod.name}”与 ${plan.conflicts.length} 个已启用 MOD 存在 ${conflictFileCount} 个冲突文件。启用后，该 MOD 将获得更高优先级并覆盖这些文件。`,
        conflicts: plan.conflicts,
        confirmLabel: "确认启用",
        cancelLabel: "暂不启用",
      });
      if (!shouldEnable) {
        return;
      }
    }
    await enableMod(mod.id, plan.requiresOverwriteConfirmation);
    await loadModViewsFromSnapshot({ preserveModOrder: true });
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    activeModAction.value = "";
  }
}

async function disableInstalledMod(mod: InstalledModSummary) {
  activeModAction.value = mod.id;
  batchOperationSummary.value = "";

  try {
    deploymentError.value = "";
    await disableMod(mod.id);
    await loadModViewsFromSnapshot({ preserveModOrder: true });
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    activeModAction.value = "";
  }
}

function batchActionLabel(action: BatchModAction) {
  const labels: Record<BatchModAction, string> = {
    enable: "启用",
    disable: "禁用",
    uninstall: "卸载",
  };
  return labels[action];
}

async function updateInstalledModsInBatch(
  action: BatchModAction,
  mods: InstalledModSummary[],
) {
  if (!mods.length) {
    return;
  }

  if (action === "enable") {
    const modsToEnable = mods.filter((mod) => !mod.enabled);
    const overwriteWarnings: string[] = [];
    for (const mod of modsToEnable) {
      try {
        const plan = await previewEnableMod(mod.id);
        if (plan.requiresOverwriteConfirmation) {
          overwriteWarnings.push(
            `${mod.name}：${plan.warnings[0] ?? "会覆盖游戏目录中未由 Acumod 记录的文件"}`,
          );
        }
      } catch {
        // 个别预检失败交由后续批量执行返回逐项错误。
      }
    }
    if (overwriteWarnings.length) {
      const shouldOverwrite = await requestConfirmation({
        title: "确认批量覆盖未纳管文件",
        message: `有 ${overwriteWarnings.length} 个 MOD 启用时会覆盖游戏目录中并非由 Acumod 记录的文件，覆盖后无法自动恢复。`,
        details: overwriteWarnings.slice(0, 12),
        confirmLabel: "确认覆盖并批量启用",
        cancelLabel: "取消",
        tone: "danger",
      });
      if (!shouldOverwrite) {
        return;
      }
    }
  }

  if (action === "uninstall") {
    const enabledCount = mods.filter((mod) => mod.enabled).length;
    const localFileCount = mods.reduce((total, mod) => total + mod.fileCount, 0);
    const detailNames = mods.slice(0, 8).map((mod) => mod.name);
    if (mods.length > detailNames.length) {
      detailNames.push(`另有 ${mods.length - detailNames.length} 个 MOD`);
    }
    const shouldUninstall = await requestConfirmation({
      title: "确认批量卸载 MOD",
      message:
        `将从 Acumod 本地库卸载 ${mods.length} 个 MOD，共 ${localFileCount} 个本地文件。` +
        (enabledCount
          ? `其中 ${enabledCount} 个当前已启用，会先按部署记录清理游戏目录。`
          : ""),
      details: detailNames,
      confirmLabel: `卸载 ${mods.length} 个 MOD`,
      tone: "danger",
    });
    if (!shouldUninstall) {
      return;
    }
  }

  activeBatchAction.value = action;
  batchOperationSummary.value = "";
  deploymentError.value = "";
  try {
    const result = await batchUpdateMods(
      action,
      mods.map((mod) => mod.id),
    );
    const warningItems = result.items.filter((item) => item.warnings.length);
    batchOperationSummary.value =
      result.message +
      (warningItems.length
        ? ` ${warningItems.map((item) => item.name).join("、")} 产生了操作提示。`
        : "");

    const failedItems = result.items.filter((item) => item.status === "failed");
    if (failedItems.length) {
      deploymentError.value =
        `以下 MOD 未能完成批量${batchActionLabel(action)}：` +
        failedItems.map((item) => item.name).join("、");
    }

    if (action === "uninstall") {
      await loadModLibraryStatus();
    }
    await loadModViewsFromSnapshot({ preserveModOrder: true });
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    activeBatchAction.value = "";
  }
}

async function enableInstalledModsInBatch(mods: InstalledModSummary[]) {
  await updateInstalledModsInBatch("enable", mods);
}

async function disableInstalledModsInBatch(mods: InstalledModSummary[]) {
  await updateInstalledModsInBatch("disable", mods);
}

async function uninstallInstalledModsInBatch(mods: InstalledModSummary[]) {
  await updateInstalledModsInBatch("uninstall", mods);
}

async function showInstalledModFolder(mod: InstalledModSummary) {
  openingModFolderId.value = mod.id;

  try {
    await openInstalledModFolder(mod.id);
    modLibraryError.value = "";
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  } finally {
    openingModFolderId.value = "";
  }
}

function remapTargetOptionLabel(group: ModelRemapGroup, targetId: string) {
  const target = group.targets.find((candidate) => candidate.targetId === targetId);
  if (!target) {
    return targetId;
  }

  if (group.modelKind === "armor") {
    const setLabel = armorSetTargetLabel(target);
    return setLabel.includes(target.modelId) ? setLabel : `${setLabel} · ${target.modelId}`;
  }

  const displayName = target.displayNames[0]
    ? localizedGameText(target.displayNames[0])
    : target.modelId;
  const sharedCount = Math.max(target.displayNames.length - 1, 0);
  return sharedCount ? `${displayName} 等 ${target.displayNames.length} 个名称 · ${target.modelId}` : `${displayName} · ${target.modelId}`;
}

function remapGroupSourceLabel(group: ModelRemapGroup) {
  if (group.modelKind === "armor") {
    return armorSetTargetLabel({
      displayNames: group.sourceDisplayNames,
      modelId: group.sourceModelIds[0] ?? "未知 ID",
    });
  }

  return group.sourceDisplayNames[0]
    ? localizedGameText(group.sourceDisplayNames[0])
    : group.sourceModelIds.join(" + ");
}

function selectRemapGroup(groupKey: string) {
  selectedRemapGroupKey.value = groupKey;
  remapTargetSearchQuery.value = "";
  const group = remapDetails.value?.groups.find((candidate) => candidate.groupKey === groupKey);
  const savedTargetId = group?.selectedTargetId ?? "";
  const isKnownTarget = group?.targets.some((target) => target.targetId === savedTargetId) ?? false;
  const usesManualSlingerTarget = Boolean(
    group?.allowsManualTarget && savedTargetId && !isKnownTarget,
  );
  selectedRemapTargetId.value = usesManualSlingerTarget
    ? MANUAL_SLINGER_TARGET
    : savedTargetId;
  if (group?.modelKind === "armor") {
    const activeTarget = group.targets.find((target) => target.targetId === savedTargetId);
    const rankEntry =
      (activeTarget ? armorMenuOrderEntry(activeTarget.modelId) : null) ??
      (group.sourceModelIds[0] ? armorMenuOrderEntry(group.sourceModelIds[0]) : null);
    remapArmorRank.value = rankEntry?.sectionKey ?? "lowHighRank";
  }
  manualSlingerTargetId.value = usesManualSlingerTarget
    ? savedTargetId.replace(/^slinger:/, "")
    : "";
  remapSaveWarnings.value = [];
  remapError.value = "";
}

function updateRemapTarget(event: Event) {
  selectedRemapTargetId.value = (event.target as HTMLSelectElement).value;
  if (selectedRemapTargetId.value !== MANUAL_SLINGER_TARGET) {
    manualSlingerTargetId.value = "";
  }
  remapSaveWarnings.value = [];
  remapError.value = "";
}

function updateManualSlingerTarget(event: Event) {
  manualSlingerTargetId.value = (event.target as HTMLInputElement).value;
  remapSaveWarnings.value = [];
  remapError.value = "";
}

function requestedRemapTargetId() {
  const group = selectedRemapGroup.value;
  if (!group) {
    return null;
  }
  const manualTarget = manualSlingerTargetId.value.trim().toLowerCase();
  if (selectedRemapTargetId.value === MANUAL_SLINGER_TARGET && manualTarget) {
    return manualTarget;
  }
  return selectedRemapTargetId.value === MANUAL_SLINGER_TARGET
    ? null
    : selectedRemapTargetId.value || null;
}

async function openRemapManager(mod: InstalledModSummary) {
  remapDetails.value = null;
  remapError.value = "";
  remapSaveWarnings.value = [];

  try {
    remapDetails.value = await getModRemapDetails(mod.id);
    modLibraryError.value = "";
    const firstGroup = remapDetails.value.groups[0];
    selectedRemapGroupKey.value = "";
    if (firstGroup) {
      selectRemapGroup(firstGroup.groupKey);
    }
  } catch (error) {
    remapError.value = userFacingError(error);
    modLibraryError.value = remapError.value;
  }
}

function closeRemapManager(force = false) {
  if (isApplyingRemap.value && !force) {
    return;
  }
  remapDetails.value = null;
  selectedRemapGroupKey.value = "";
  selectedRemapTargetId.value = "";
  remapTargetSearchQuery.value = "";
  manualSlingerTargetId.value = "";
  remapSaveWarnings.value = [];
  remapError.value = "";
}

async function applySelectedRemap() {
  const details = remapDetails.value;
  const group = selectedRemapGroup.value;
  if (!details || !group) {
    return;
  }
  if (
    selectedRemapTargetId.value === MANUAL_SLINGER_TARGET &&
    !manualSlingerTargetId.value.trim()
  ) {
    remapError.value = "请输入飞翔爪编号。";
    return;
  }

  isApplyingRemap.value = true;
  remapError.value = "";
  try {
    const plan = await previewModRemap(
      details.modId,
      group.groupKey,
      requestedRemapTargetId(),
    );
    remapSaveWarnings.value = plan.warnings;
    if (plan.warnings.length) {
      const shouldSave = await requestConfirmation({
        title: "确认保存模型修改",
        message: "此修改需要在游戏中确认相关效果是否正常。",
        details: plan.warnings,
        confirmLabel: "仍要保存",
      });
      if (!shouldSave) {
        return;
      }
    }
    await applyModRemap(details.modId, group.groupKey, plan.targetId);
    await loadModViewsFromSnapshot();
    closeRemapManager(true);
  } catch (error) {
    remapError.value = userFacingError(error);
  } finally {
    isApplyingRemap.value = false;
  }
}

async function uninstallInstalledMod(mod: InstalledModSummary) {
  activeModAction.value = mod.id;
  batchOperationSummary.value = "";

  try {
    const plan = await previewUninstallMod(mod.id);
    deploymentError.value = "";

    const shouldUninstall = await requestConfirmation({
      title: "确认卸载 MOD",
      message:
        `卸载“${mod.name}”会删除 Acumod 本地 MOD 库副本 ${plan.libraryFileCount} 个文件` +
        (plan.deployedFileCount > 0
          ? `，并先清理游戏目录中已记录的 ${plan.deployedFileCount} 个部署文件。`
          : "。"),
      confirmLabel: "卸载 MOD",
      tone: "danger",
    });

    if (!shouldUninstall) {
      return;
    }

    await uninstallMod(mod.id);
    await loadModLibraryStatus();
    await loadModViewsFromSnapshot();
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    activeModAction.value = "";
  }
}

async function restoreAllInstalledMods() {
  isRestoringAll.value = true;
  batchOperationSummary.value = "";

  try {
    const plan = await previewRestoreAllMods();
    deploymentError.value = "";

    if (plan.affectedModCount === 0) {
      return;
    }

    const shouldRestore = await requestConfirmation({
      title: "确认一键还原",
      message: `一键还原会禁用 ${plan.affectedModCount} 个 MOD，并删除 ${plan.deployedFileCount} 个由 Acumod 记录的部署文件。`,
      confirmLabel: "一键还原",
      tone: "danger",
    });

    if (!shouldRestore) {
      return;
    }

    await restoreAllMods();
    await loadModViewsFromSnapshot();
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    isRestoringAll.value = false;
  }
}

/** 保存并增量应用全局冲突 MOD 优先级（仅覆写实际发生胜出者变化的文件）。 */
async function applyGlobalConflictPriority(modOrder: string[]) {
  if (!modOrder.length || isApplyingConflict.value) {
    return;
  }

  isApplyingConflict.value = true;
  conflictActionError.value = "";
  conflictActionMessage.value = "";

  try {
    const plan = await previewApplyGlobalConflictOrder(modOrder);
    if (plan.requiresOverwriteConfirmation || plan.changedFileCount > 0) {
      const shouldApply = await requestConfirmation({
        title: "确认应用全局冲突优先级",
        message: plan.requiresOverwriteConfirmation
          ? `检测到游戏目录中存在未由 Acumod 记录的同名文件，继续将覆写 ${plan.changedFileCount} 个冲突文件。`
          : `将保存新的全局优先级，并增量更新 ${plan.changedFileCount} / ${plan.conflictFileCount} 个冲突文件。`,
        confirmLabel: "应用优先级",
      });
      if (!shouldApply) {
        return;
      }
    }

    const result = await applyGlobalConflictOrder(
      modOrder,
      plan.requiresOverwriteConfirmation,
    );
    await loadModViewsFromSnapshot({ preserveModOrder: true });
    conflictActionMessage.value = result.message;
  } catch (error) {
    conflictActionError.value = userFacingError(error);
  } finally {
    isApplyingConflict.value = false;
  }
}

async function loadModPresets() {
  try {
    modPresets.value = await listModPresets();
    presetError.value = "";
  } catch (error) {
    presetError.value = userFacingError(error);
  }
}

async function handleCreatePreset(payload: { name: string; includeModelRemaps: boolean }) {
  if (isPresetAction.value) return;
  isPresetAction.value = true;
  presetError.value = "";
  try {
    const created = await createModPreset(payload.name, payload.includeModelRemaps);
    await loadModPresets();
    batchOperationSummary.value = `已保存预设「${created.name}」（${created.enabledModIds.length} 个已启用 MOD）。`;
  } catch (error) {
    presetError.value = userFacingError(error);
  } finally {
    isPresetAction.value = false;
  }
}

async function handleOverwritePreset(preset: ModPreset) {
  if (isPresetAction.value) return;
  const confirmed = await requestConfirmation({
    title: "覆盖更新预设",
    message: `确定用当前已启用的 ${enabledModCount.value} 个 MOD 覆盖预设「${preset.name}」吗？`,
    confirmLabel: "确认覆盖",
  });
  if (!confirmed) return;

  isPresetAction.value = true;
  presetError.value = "";
  try {
    const updated = await updateModPresetFromCurrent(preset.id);
    await loadModPresets();
    batchOperationSummary.value = `已更新预设「${updated.name}」（${updated.enabledModIds.length} 个已启用 MOD）。`;
  } catch (error) {
    presetError.value = userFacingError(error);
  } finally {
    isPresetAction.value = false;
  }
}

async function handleRenamePreset(payload: { presetId: string; name: string }) {
  if (isPresetAction.value) return;
  isPresetAction.value = true;
  presetError.value = "";
  try {
    const renamed = await renameModPreset(payload.presetId, payload.name);
    await loadModPresets();
    batchOperationSummary.value = `已将预设重命名为「${renamed.name}」。`;
  } catch (error) {
    presetError.value = userFacingError(error);
  } finally {
    isPresetAction.value = false;
  }
}

async function handleTogglePresetIncludeRemaps(payload: {
  presetId: string;
  includeModelRemaps: boolean;
}) {
  if (isPresetAction.value) return;
  isPresetAction.value = true;
  presetError.value = "";
  try {
    await setModPresetIncludeRemaps(payload.presetId, payload.includeModelRemaps);
    await loadModPresets();
  } catch (error) {
    presetError.value = userFacingError(error);
  } finally {
    isPresetAction.value = false;
  }
}

async function handleDeletePreset(preset: ModPreset) {
  if (isPresetAction.value) return;
  const confirmed = await requestConfirmation({
    title: "删除 MOD 预设",
    message: `确定删除预设「${preset.name}」吗？仅删除预设记录，不会卸载或修改任何 MOD。`,
    confirmLabel: "删除预设",
    tone: "danger",
  });
  if (!confirmed) return;

  isPresetAction.value = true;
  presetError.value = "";
  try {
    await deleteModPreset(preset.id);
    await loadModPresets();
    batchOperationSummary.value = `已删除预设「${preset.name}」。`;
  } catch (error) {
    presetError.value = userFacingError(error);
  } finally {
    isPresetAction.value = false;
  }
}

async function openApplyPresetPreview(preset: ModPreset) {
  if (isPresetAction.value || isApplyingPreset.value) return;
  presetError.value = "";
  try {
    const plan = await previewApplyModPreset(preset.id, preset.includeModelRemaps);
    pendingPresetIncludeRemaps.value = plan.includeModelRemaps;
    pendingPresetPlan.value = plan;
  } catch (error) {
    deploymentError.value = userFacingError(error);
  }
}

async function togglePendingPresetRemaps(event: Event) {
  const plan = pendingPresetPlan.value;
  if (!plan || isApplyingPreset.value) return;
  const nextInclude = (event.target as HTMLInputElement).checked;
  pendingPresetIncludeRemaps.value = nextInclude;
  try {
    pendingPresetPlan.value = await previewApplyModPreset(plan.presetId, nextInclude);
  } catch (error) {
    deploymentError.value = userFacingError(error);
  }
}

function closePendingPresetDialog() {
  if (isApplyingPreset.value) return;
  pendingPresetPlan.value = null;
}

async function confirmApplyPreset() {
  const plan = pendingPresetPlan.value;
  if (!plan || isApplyingPreset.value) return;
  isApplyingPreset.value = true;
  deploymentError.value = "";
  batchOperationSummary.value = "";
  try {
    const result = await applyModPreset(
      plan.presetId,
      pendingPresetIncludeRemaps.value,
      true,
    );
    pendingPresetPlan.value = null;
    await Promise.all([refreshModViews(), loadModPresets()]);
    batchOperationSummary.value = result.message;
  } catch (error) {
    deploymentError.value = userFacingError(error);
  } finally {
    isApplyingPreset.value = false;
  }
}

const STUDIO_SETTLE_DELAY_STORAGE_KEY = "acumod.studioSettleDelayMs";
function loadStoredStudioSettleDelayMs(): number {
  try {
    const raw = window.localStorage.getItem(STUDIO_SETTLE_DELAY_STORAGE_KEY);
    const parsed = raw ? Number(raw) : NaN;
    if (Number.isFinite(parsed) && parsed >= 300 && parsed <= 5000) {
      return Math.round(parsed);
    }
  } catch {
    // 忽略存储读取异常，使用默认延迟
  }
  return 1000;
}

const studioCovers = ref<Record<string, StudioPreviewCoverEntry>>({});
const capturingStudioModId = ref("");
const studioBatchProgress = ref<StudioBatchCaptureProgress | null>(null);
const lightboxStudioModId = ref("");
const lightboxStudioMod = computed(
  () => installedMods.value.find((m) => m.id === lightboxStudioModId.value) ?? null,
);
const detailCardTarget = ref<{ modId: string; branchGroupId: string | null } | null>(null);
const detailCardBranchGroup = computed(() => {
  const target = detailCardTarget.value;
  if (!target?.branchGroupId) return null;
  return modBranchGroups.value.find((g) => g.id === target.branchGroupId) ?? null;
});
const detailCardBranchMods = computed(() => {
  const group = detailCardBranchGroup.value;
  if (!group) return [];
  const byId = new Map(installedMods.value.map((m) => [m.id, m]));
  return group.modIds
    .map((id) => byId.get(id))
    .filter((m): m is InstalledModSummary => Boolean(m));
});
const detailCardMod = computed(() => {
  const target = detailCardTarget.value;
  if (!target) return null;
  if (detailCardBranchMods.value.length) {
    return (
      detailCardBranchMods.value.find((m) => m.id === target.modId) ??
      detailCardBranchMods.value[0]
    );
  }
  return installedMods.value.find((m) => m.id === target.modId) ?? null;
});
const studioSettleDelayMs = ref<number>(loadStoredStudioSettleDelayMs());
let stopStudioBatchProgressListener: (() => void) | null = null;

function updateStudioSettleDelayMs(ms: number) {
  const clamped = Math.max(300, Math.min(5000, Math.round(ms)));
  studioSettleDelayMs.value = clamped;
  try {
    window.localStorage.setItem(STUDIO_SETTLE_DELAY_STORAGE_KEY, String(clamped));
  } catch {
    // 忽略持久化异常
  }
}

async function loadStudioPreviewCovers() {
  try {
    const entries = await listStudioPreviewCovers();
    const map: Record<string, StudioPreviewCoverEntry> = {};
    for (const entry of entries) {
      map[entry.modId] = entry;
    }
    studioCovers.value = map;
  } catch {
    // 封面缓存读取失败不影响传统 MOD 管理核心流程
  }
}

async function captureSingleStudioCover(mod: InstalledModSummary) {
  if (capturingStudioModId.value || studioBatchProgress.value?.running) {
    return;
  }
  capturingStudioModId.value = mod.id;
  modLibraryError.value = "";
  try {
    const entry = await captureModStudioPreview(mod.id, studioSettleDelayMs.value);
    studioCovers.value = {
      ...studioCovers.value,
      [entry.modId]: entry,
    };
    batchOperationSummary.value = `已为「${mod.name}」拍摄实机封面（${entry.width}×${entry.height}），角色外观已还原。`;
  } catch (error) {
    modLibraryError.value = `实机拍封面失败：${userFacingError(error)}`;
  } finally {
    capturingStudioModId.value = "";
  }
}

async function captureBatchStudioCovers(mods: InstalledModSummary[], skipExisting: boolean) {
  if (capturingStudioModId.value || studioBatchProgress.value?.running) {
    return;
  }
  if (!mods.length) {
    return;
  }
  modLibraryError.value = "";
  batchOperationSummary.value = "";
  try {
    const summary = await captureBatchModStudioPreviews({
      modIds: mods.map((m) => m.id),
      skipExisting,
      settleDelayMs: studioSettleDelayMs.value,
    });
    const secs = (summary.elapsedMs / 1000).toFixed(1);
    const statusText = summary.cancelled ? "批量实机拍摄已中止并回滚" : "批量实机拍摄完成";
    batchOperationSummary.value = `${statusText}：成功 ${summary.succeeded} 套，跳过 ${summary.skipped} 套，失败 ${summary.failed} 套（耗时 ${secs}s，已清理临时槽位并还原角色外观）。`;
    if (summary.failedItems.length) {
      const sample = summary.failedItems
        .slice(0, 2)
        .map((item) => `${item.modName}（${item.reason}）`)
        .join("；");
      modLibraryError.value = `部分 MOD 拍摄失败：${sample}${summary.failedItems.length > 2 ? ` 等共 ${summary.failedItems.length} 项` : ""}`;
    }
  } catch (error) {
    modLibraryError.value = `批量实机拍摄失败：${userFacingError(error)}`;
    studioBatchProgress.value = null;
  }
}

async function startBatchCaptureAllUncapturedArmor() {
  const uncaptured = installedMods.value.filter(
    (mod) =>
      !studioCovers.value[mod.id] &&
      mod.originalModelReplacements.some(
        (rep) => rep.modelKind === "armor" && rep.modelId.toLowerCase().startsWith("pl"),
      ) &&
      mod.files.some((f) => {
        const p = f.deployRelativePath.replace(/\\/g, "/").toLowerCase();
        return (p.includes("pl/f_equip/pl") || p.includes("pl/m_equip/pl")) && p.endsWith(".mod3");
      }),
  );
  if (!uncaptured.length) {
    batchOperationSummary.value = "所有防具 MOD 均已拍摄实机封面。";
    return;
  }
  await captureBatchStudioCovers(uncaptured, true);
}

async function cancelBatchStudioCapture() {
  try {
    await cancelStudioBatchCapture();
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  }
}

function openStudioCoverLightbox(mod: InstalledModSummary) {
  lightboxStudioModId.value = mod.id;
}

function openModCardDetailModal(payload: {
  mod: InstalledModSummary;
  branchGroup: ModBranchGroup | null;
  branchMods: InstalledModSummary[];
}) {
  detailCardTarget.value = {
    modId: payload.mod.id,
    branchGroupId: payload.branchGroup?.id ?? null,
  };
}

async function deleteSingleStudioCover(modId: string) {
  try {
    await deleteStudioPreviewCover(modId);
    const next = { ...studioCovers.value };
    delete next[modId];
    studioCovers.value = next;
    if (lightboxStudioModId.value === modId) {
      lightboxStudioModId.value = "";
    }
  } catch (error) {
    modLibraryError.value = userFacingError(error);
  }
}

onMounted(() => {
  void loadAppInfo();
  void loadGameStatus();
  void loadGameTextSettings();
  void loadModLibraryStatus();
  void loadModPresets();
  void loadStudioPreviewCovers();
  void listenStudioBatchProgress((progress) => {
    studioBatchProgress.value = progress.running ? progress : null;
    if (progress.latestCover) {
      studioCovers.value = {
        ...studioCovers.value,
        [progress.latestCover.modId]: progress.latestCover,
      };
    }
  })
    .then((unlisten) => {
      if (isComponentUnmounted) {
        unlisten();
        return;
      }
      stopStudioBatchProgressListener = unlisten;
    })
    .catch(() => {
      // Browser-only Vite development has no Tauri event API.
    });
  void listenOperationProgress(updateOperationStatus)
    .then((unlisten) => {
      if (isComponentUnmounted) {
        unlisten();
        return;
      }
      stopOperationProgressListener = unlisten;
    })
    .catch(() => {
      // Browser-only Vite development has no Tauri event API.
    })
    .finally(() => {
      void loadModViewsFromSnapshot();
    });
  void getCurrentWebview()
    .onDragDropEvent((event) => {
      if (event.payload.type === "enter" || event.payload.type === "over") {
        isDragActive.value = true;
        return;
      }

      if (event.payload.type === "leave") {
        isDragActive.value = false;
        return;
      }

      void handleDroppedPaths(event.payload.paths);
    })
    .then((unlisten) => {
      if (isComponentUnmounted) {
        unlisten();
        return;
      }
      stopDragListener = unlisten;
    })
    .catch(() => {
      // Browser-only Vite development has no Tauri webview drag-drop API.
    });
});

onBeforeUnmount(() => {
  isComponentUnmounted = true;
  finishConfirmation(false);
  stopDragListener?.();
  stopOperationProgressListener?.();
  stopStudioBatchProgressListener?.();
  if (clearOperationStatusTimer) {
    clearTimeout(clearOperationStatusTimer);
  }
});
</script>

<template>
  <div class="app-frame">
    <WindowTitlebar />
    <main class="app-shell">
    <AppSidebar
      :active-view="activeView"
      :conflict-count="conflictingModIds.size"
      :mod-count="installedMods.length"
      :enabled-mod-count="enabledModCount"
      :is-launching-game="isLaunchingGame"
      @select="selectWorkspace"
      @launch-game="launchGame"
    />

    <div class="app-workspace" :class="{ 'agent-view-active': activeView === 'agent' }">
      <AppTopbar
        :active-view="activeView"
        :is-refreshing="
          isLoadingGame ||
          isLoadingApp ||
          isLoadingModLibrary ||
          isRefreshingModViews ||
          isOperationInProgress
        "
        @refresh="refreshCurrentWorkspace"
      >
        <template v-if="activeView === 'library'" #title-extra>
          <ModPresetPopover
            :presets="modPresets"
            :current-enabled-mod-ids="enabledModIds"
            :is-busy="isPresetAction || isApplyingPreset || isOperationInProgress"
            :error="presetError"
            @create="handleCreatePreset"
            @apply="openApplyPresetPreview"
            @overwrite="handleOverwritePreset"
            @rename="handleRenamePreset"
            @toggle-include-remaps="handleTogglePresetIncludeRemaps"
            @delete="handleDeletePreset"
          />
        </template>
        <template v-if="activeView === 'library'" #actions>
          <ModLibraryToolbar
            :is-category-action="isCategoryAction"
            :is-order-action="isUpdatingModOrder"
            :search-query="modSearchQuery"
            :category-filter="modCategoryFilter"
            :status-filter="modStatusFilter"
            :conflict-filter="modConflictFilter"
            :sort="modSort"
            :sort-direction="modSortDirection"
            :prioritize-branch-groups="prioritizeBranchGroups"
            :categories="availableModCategories"
            @manage-categories="openCategoryManager()"
            @update-search-query="modSearchQuery = $event"
            @update-category-filter="modCategoryFilter = $event"
            @update-status-filter="modStatusFilter = $event"
            @update-conflict-filter="modConflictFilter = $event"
            @update-sort="modSort = $event"
            @update-sort-direction="modSortDirection = $event"
            @update-prioritize-branch-groups="prioritizeBranchGroups = $event"
            @apply-sort="applyCurrentSortAsManualOrder"
          />
          <button
            type="button"
            class="secondary-button topbar-compact-button"
            :disabled="installedMods.length < 2 || isUpdatingBranchGroups"
            title="自动识别并创建分支组"
            @click="findBranchGroupSuggestions"
          >
            自动分组
          </button>
        </template>
      </AppTopbar>
      <OperationStatusBar
        :operation="activeOperation"
        :default-text="statusBarDefaultText"
        :notice-text="statusBarNotice?.text"
        :notice-kind="statusBarNotice?.kind"
        @dismiss-notice="dismissStatusBarNotice"
      />

      <div
        class="workspace-content"
        :class="{
          'library-content': activeView === 'library',
          'agent-content': activeView === 'agent',
          'appearance-content': activeView === 'appearance',
        }"
      >
        <div v-show="activeView === 'settings'" class="workspace-page">
          <section class="panel">
      <div class="panel-heading">
        <div>
          <h2>游戏目录</h2>
          <p>{{ gameStatusMessage }}</p>
        </div>
        <div class="section-actions">
          <button
            type="button"
            class="danger-button"
            :disabled="isRestoringAll || !installedMods.length"
            title="停用所有已启用 MOD 并清理已部署到游戏目录的文件，恢复纯净游戏状态"
            @click="restoreAllInstalledMods"
          >
            {{ isRestoringAll ? "还原中" : "还原纯净游戏" }}
          </button>
          <button type="button" :disabled="isLoadingGame" @click="autoDetectGameDirectory">
            {{ isLoadingGame ? "处理中" : "自动检测" }}
          </button>
        </div>
      </div>

      <form class="path-form" @submit.prevent="saveManualPath">
        <label for="game-path">MHW 根目录</label>
        <div class="path-row">
          <input
            id="game-path"
            v-model.trim="manualPath"
            type="text"
            autocomplete="off"
            placeholder="C:\Program Files (x86)\Steam\steamapps\common\Monster Hunter World"
          />
          <button type="submit" :disabled="isLoadingGame || !manualPath">保存</button>
          <button type="button" :disabled="isLoadingGame" @click="chooseGameDirectory">选择目录</button>
        </div>
      </form>

      <p v-if="gameError" class="error">{{ gameError }}</p>
          </section>

          <section class="panel secondary">
            <div class="panel-heading">
              <div>
                <h2>游戏文本语言</h2>
                <p>切换武器、防具等游戏内容名称，不改变 Acumod 界面语言。</p>
              </div>
              <label class="game-text-language-control">
                <span>名称语言</span>
                <select
                  :value="gameTextLanguage"
                  :disabled="isSavingGameTextLanguage"
                  @change="updateGameTextLanguage"
                >
                  <option value="simplifiedChinese">简体中文</option>
                  <option value="traditionalChinese">繁體中文</option>
                </select>
              </label>
            </div>
            <p v-if="gameTextError" class="error settings-inline-error">{{ gameTextError }}</p>
          </section>

          <AgentSettingsPanel />

          <section class="panel secondary">
            <div class="panel-heading compact">
              <div>
                <h2>应用信息</h2>
                <p v-if="isLoadingApp">Loading...</p>
                <p v-else-if="appError" class="error">{{ appError }}</p>
                <p v-else>{{ appInfo ? "应用运行正常。" : "尚未读取应用信息。" }}</p>
              </div>
            </div>

            <dl v-if="appInfo" class="facts compact-facts">
              <div>
                <dt>名称</dt>
                <dd>{{ appInfo.name }}</dd>
              </div>
              <div>
                <dt>版本</dt>
                <dd>{{ appInfo.version }}</dd>
              </div>
            </dl>
          </section>
        </div>

        <div v-show="activeView === 'import'" class="workspace-page">
          <section class="panel">
      <div class="panel-heading">
        <div>
          <h2>识别 MOD</h2>
          <p>{{ importHeaderMessage }}</p>
        </div>
        <span class="status-pill" :class="importStatusClass">{{ importStatusLabel }}</span>
      </div>

      <form class="path-form" @submit.prevent="runImportPreview">
        <label for="import-path">本地 MOD 文件夹</label>
        <div class="path-row">
          <input
            id="import-path"
            v-model.trim="importPath"
            type="text"
            autocomplete="off"
            placeholder="D:\下载\太刀外观 MOD"
          />
          <button type="submit" :disabled="isPreviewingImport || !importPath">
            {{ isPreviewingImport ? "识别中" : "识别 MOD" }}
          </button>
          <button type="button" :disabled="isPreviewingImport" @click="chooseModFolder">选择文件夹</button>
        </div>
      </form>

      <form class="path-form" @submit.prevent="submitArchiveImport">
        <label for="archive-path">本地 MOD 压缩包</label>
        <div class="path-row">
          <input
            id="archive-path"
            v-model.trim="archivePath"
            type="text"
            autocomplete="off"
            placeholder="D:\下载\太刀外观 MOD.zip"
          />
          <button type="submit" :disabled="isInstallingArchive || isBatchArchiveImporting || !archivePath">
            {{ isInstallingArchive ? "解包导入中" : "导入压缩包" }}
          </button>
          <button type="button" :disabled="isInstallingArchive || isBatchArchiveImporting" @click="chooseModArchive">
            选择压缩包
          </button>
        </div>
        <p class="hint">支持 .zip / .7z / .rar；可多选或批量拖入，压缩包会按顺序导入。</p>
      </form>

      <section v-if="batchArchiveImportItems.length" class="batch-archive-import">
        <div class="section-title-row">
          <div>
            <h3>批量导入</h3>
            <p class="hint">
              {{
                batchArchiveImportSummary ||
                (isBatchArchiveImporting ? "正在按顺序导入；遇到同名、多分支或含额外文件的压缩包会暂停等待处理。" : "最近一次批量导入结果")
              }}
            </p>
          </div>
        </div>
        <ul class="batch-archive-import-list">
          <li v-for="item in batchArchiveImportItems" :key="item.path">
            <span class="batch-archive-name">{{ importSourceDisplayName(item.path) }}</span>
            <span class="batch-archive-status" :class="`status-${item.status}`">
              {{ batchArchiveStatusLabel(item.status) }}
            </span>
            <small>{{ item.message }}</small>
          </li>
        </ul>
      </section>

      <div
        v-if="importPreview?.requiresGameRootConfirmation"
        ref="extraFilesConfirmationSection"
        class="notice warning-notice"
        tabindex="-1"
      >
        <p>此 MOD 没有可识别的 nativePC 结构，请确认它是否应安装到游戏根目录。</p>
        <div class="section-actions">
          <button
            v-if="activeBatchArchiveItem()?.status === 'needsConfirmation'"
            type="button"
            class="secondary-button"
            :disabled="isPreviewingImport"
            @click="skipActiveBatchArchiveConfirmation"
          >
            跳过此压缩包
          </button>
          <button type="button" :disabled="isPreviewingImport" @click="confirmGameRootPreview">
            按游戏根目录识别
          </button>
        </div>
      </div>

      <div
        v-if="importPreview?.extraFiles.length"
        ref="extraFilesConfirmationSection"
        class="preview-block extra-files-section"
        tabindex="-1"
      >
        <div class="section-title-row">
          <div>
            <h3>确认额外 / 外层文件（{{ selectedExtraSourcePaths.length }} / {{ importPreview.extraFiles.length }}）</h3>
            <p class="hint">
              以下文件位于标准 MOD 目录之外或属于非游戏附带文件。Acumod 不会自动静默丢弃任何文件，请按需勾选是否一并导入：
            </p>
          </div>
          <div class="candidate-selection-actions">
            <button type="button" class="text-button" @click="selectRecommendedExtraFiles">
              仅选推荐
            </button>
            <button type="button" class="text-button" @click="selectAllExtraFiles">
              全选
            </button>
            <button type="button" class="text-button" @click="clearExtraFilesSelection">
              全不选
            </button>
          </div>
        </div>
        <ul class="extra-files-list">
          <li v-for="file in importPreview.extraFiles" :key="file.sourcePath">
            <label class="extra-file-choice">
              <input
                v-model="selectedExtraSourcePaths"
                type="checkbox"
                :value="file.sourcePath"
              />
              <span class="extra-file-body">
                <span class="extra-file-top">
                  <strong>{{ file.sourceRelativePath }}</strong>
                  <span class="extra-file-category" :class="`cat-${file.category}`">
                    {{ extraFileCategoryLabel(file.category) }}
                  </span>
                </span>
                <small class="extra-file-target">
                  目标位置：{{ file.deployRelativePath }}
                </small>
                <small class="extra-file-reason">{{ file.reason }}</small>
              </span>
            </label>
          </li>
        </ul>
      </div>

      <div
        v-if="importPreview?.status === 'ready'"
        class="notice"
        :class="importPreview.requiresExtraFilesConfirmation ? 'warning-notice' : 'success-notice'"
      >
        <p>
          已识别 {{ importPreview.fileCount }} 个标准文件（{{ deployRootLabel(importPreview.deployRoot) }}）<template
            v-if="importPreview.extraFiles.length"
          >，另已勾选 {{ selectedExtraSourcePaths.length }} / {{ importPreview.extraFiles.length }} 个额外文件（未勾选的 {{
              importPreview.extraFiles.length - selectedExtraSourcePaths.length
            }} 个将不导入）</template>；导入仅复制到本地 MOD 库，不会立即写入游戏目录。
        </p>
        <div class="section-actions">
          <button
            v-if="activeBatchArchiveItem()?.status === 'needsConfirmation'"
            type="button"
            class="secondary-button"
            :disabled="isInstallingMod"
            @click="skipActiveBatchArchiveConfirmation"
          >
            跳过此压缩包
          </button>
          <button type="button" :disabled="isInstallingMod" @click="submitPreviewedMod">
            {{
              isInstallingMod
                ? "导入中"
                : importPreview.extraFiles.length
                  ? "确认并导入到 MOD 库"
                  : "导入到 MOD 库"
            }}
          </button>
        </div>
      </div>

      <p v-if="modLibraryError" class="error">{{ modLibraryError }}</p>
      <p v-if="importError" class="error">{{ importError }}</p>
      <p v-if="archiveError" class="error">{{ archiveError }}</p>

      <div
        v-if="importPreview?.candidates.length"
        ref="candidateSelectionSection"
        class="preview-block candidate-selection-section"
        tabindex="-1"
      >
        <div class="section-title-row">
          <h3>选择 MOD 分支</h3>
          <div class="section-actions">
            <button
              v-if="activeBatchArchiveItem()?.status === 'needsCandidate'"
              type="button"
              class="secondary-button"
              :disabled="isInstallingMod"
              @click="skipActiveBatchArchiveCandidate"
            >
              跳过此压缩包
            </button>
            <button
              type="button"
              class="secondary-button"
              :disabled="isInstallingMod || !selectedCandidateRootPaths.length"
              @click="installSelectedCandidate"
            >
              {{ isInstallingMod ? "导入中" : `导入所选 ${selectedCandidateRootPaths.length} 个分支` }}
            </button>
          </div>
        </div>
        <div class="candidate-import-options">
          <div class="candidate-mode-control" role="radiogroup" aria-label="分支导入方式">
            <label>
              <input v-model="candidateImportMode" type="radio" value="branchGroup" />
              <span>作为分支组导入</span>
            </label>
            <label>
              <input v-model="candidateImportMode" type="radio" value="standalone" />
              <span>作为独立 MOD 导入</span>
            </label>
          </div>
          <label v-if="candidateImportMode === 'branchGroup' && selectedCandidateRootPaths.length > 1" class="group-name-field">
            <span>分支组名称</span>
            <input v-model="candidateGroupName" maxlength="120" />
          </label>
          <div class="candidate-selection-actions">
            <button
              type="button"
              class="text-button"
              @click="selectedCandidateRootPaths = importPreview.candidates.map((candidate) => candidate.rootPath)"
            >
              全选
            </button>
            <button type="button" class="text-button" @click="selectedCandidateRootPaths = []">清空</button>
          </div>
        </div>
        <ul class="candidate-list">
          <li v-for="candidate in importPreview.candidates" :key="candidate.rootPath">
            <label class="candidate-choice">
              <input
                v-model="selectedCandidateRootPaths"
                type="checkbox"
                :value="candidate.rootPath"
              />
              <span>
                <strong>{{ candidate.relativePath || candidate.rootPath }}</strong>
                <small>
                  {{ candidate.fileCount }} 个文件 / {{ deployRootLabel(candidate.deployRoot) }}
                  <template v-if="candidate.requiresGameRootConfirmation"> / 需确认游戏根目录</template>
                </small>
              </span>
            </label>
            <label class="branch-name-field">
              <span>分支名称</span>
              <input v-model="candidateBranchNames[candidate.rootPath]" maxlength="120" />
            </label>
          </li>
        </ul>
      </div>

      <details v-if="previewedFiles.length" class="preview-block">
        <summary>查看将导入的文件（显示前 {{ previewedFiles.length }} / 共 {{ importPreview?.fileCount ?? previewedFiles.length }} 个）</summary>
        <ul class="file-preview">
          <li v-for="file in previewedFiles" :key="file.sourcePath">
            <span>{{ file.sourceRelativePath }}</span>
            <strong>{{ file.deployRelativePath }}</strong>
          </li>
        </ul>
      </details>

      <div v-if="importPreview?.warnings.length" class="preview-block">
        <h3>警告</h3>
        <ul class="compact-list">
          <li v-for="warning in importPreview.warnings" :key="warning">
            <span>{{ warning }}</span>
          </li>
        </ul>
      </div>

      <section class="legacy-box-import">
        <div class="section-title-row">
          <div>
            <h3>从狩技 MOD 盒子导入</h3>
            <p class="hint">扫描和状态检测只读取游戏文件；导入保存本地副本后会自动判断实际启用状态，不会改写游戏目录。</p>
          </div>
        </div>

        <form class="path-form compact-path-form" @submit.prevent="scanLegacyBox">
          <label for="legacy-box-path">狩技 MOD 盒子目录</label>
          <div class="path-row">
            <input
              id="legacy-box-path"
              v-model.trim="legacyBoxPath"
              type="text"
              autocomplete="off"
              placeholder="E:\Games\MHWI\狩技MOD盒子"
            />
            <button type="submit" :disabled="isScanningLegacyBox || !legacyBoxPath">
              {{ isScanningLegacyBox ? "扫描中" : "扫描盒子" }}
            </button>
            <button type="button" :disabled="isScanningLegacyBox" @click="chooseLegacyBoxDirectory">选择目录</button>
          </div>
        </form>

        <p v-if="legacyBoxError" class="error">{{ legacyBoxError }}</p>

        <dl v-if="legacyBoxScan" class="facts compact-facts">
          <div>
            <dt>盒子游戏目录</dt>
            <dd>{{ legacyBoxScan.boxGamePath ?? "未记录" }}</dd>
          </div>
          <div>
            <dt>目录核验</dt>
            <dd>{{ legacyBoxScan.isBoxGamePathValid ? "可用" : "不可用，未核验游戏文件" }}</dd>
          </div>
          <div>
            <dt>与 Acumod 设置</dt>
            <dd>
              {{ legacyBoxScan.gamePathsMatch === true ? "游戏目录一致" : legacyBoxScan.gamePathsMatch === false ? "游戏目录不同" : "未设置 Acumod 游戏目录" }}
            </dd>
          </div>
          <div>
            <dt>盒子 MOD</dt>
            <dd>{{ legacyBoxScan.mods.length }} 个</dd>
          </div>
        </dl>

        <div v-if="legacyBoxScan" class="preview-block">
          <div class="section-title-row">
            <h3>选择要导入的 MOD</h3>
            <div class="section-actions">
              <span class="selection-count">已选择 {{ selectedLegacyBoxModCount }} 个</span>
              <button
                type="button"
                class="secondary-button"
                :disabled="isImportingLegacyBox || selectedLegacyBoxModCount === legacyBoxScan.mods.length"
                @click="selectAllLegacyBoxMods"
              >
                全选
              </button>
              <button
                type="button"
                class="secondary-button"
                :disabled="isImportingLegacyBox || !selectedLegacyBoxModCount"
                @click="clearLegacyBoxModSelection"
              >
                清空
              </button>
              <button
                type="button"
                class="secondary-button"
                :disabled="isImportingLegacyBox || !selectedLegacyBoxModCount"
                @click="importSelectedLegacyBoxMods"
              >
                {{ isImportingLegacyBox ? "导入中" : "导入到 MOD 库" }}
              </button>
              <button
                type="button"
                class="secondary-button"
                :disabled="isImportingLegacyBox || isRefreshingGameModStates"
                @click="refreshLegacyBoxGameModStates"
              >
                {{ isRefreshingGameModStates ? "检测中" : "检测游戏实际状态" }}
              </button>
            </div>
          </div>

          <div class="legacy-box-table-wrap">
            <table class="legacy-box-table">
              <thead>
                <tr>
                  <th scope="col">导入</th>
                  <th scope="col">名称</th>
                  <th scope="col">盒子记录</th>
                  <th scope="col">初步文件比对</th>
                  <th scope="col">文件</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="mod in legacyBoxScan.mods"
                  :key="mod.moduleId"
                  :class="{ selected: selectedLegacyBoxModuleId === mod.moduleId }"
                  @click="selectedLegacyBoxModuleId = mod.moduleId"
                >
                  <td @click.stop>
                    <input
                      v-model="selectedLegacyBoxModuleIds"
                      class="legacy-box-checkbox"
                      type="checkbox"
                      :value="mod.moduleId"
                      :aria-label="'选择 ' + mod.name"
                    />
                  </td>
                  <td>
                    <strong>{{ mod.name }}</strong>
                    <small v-if="mod.modType">{{ mod.modType }}</small>
                  </td>
                  <td>{{ legacyBoxRecordLabel(mod) }}</td>
                  <td>
                    <span class="legacy-box-status" :class="legacyBoxDeploymentClass(mod)">
                      {{ legacyBoxDeploymentLabel(mod) }}
                    </span>
                    <small>
                      一致 {{ mod.deployment.matchingFileCount }} / {{ mod.deployment.totalFileCount }}
                    </small>
                  </td>
                  <td>{{ mod.fileCount }} 个 · {{ formatFileSize(mod.totalSizeBytes) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <div v-if="selectedLegacyBoxMod" class="preview-block">
          <div class="section-title-row">
            <h3>安装文件：{{ selectedLegacyBoxMod.name }}</h3>
            <span class="selection-count">共 {{ selectedLegacyBoxMod.fileCount }} 个</span>
          </div>
          <ul class="file-preview legacy-box-file-preview">
            <li v-for="file in previewedLegacyBoxFiles" :key="file.sourceRelativePath">
              <span>{{ file.sourceRelativePath }}</span>
              <strong>{{ formatFileSize(file.fileSizeBytes) }}</strong>
            </li>
          </ul>
          <p v-if="selectedLegacyBoxMod.fileCount > previewedLegacyBoxFiles.length" class="hint">
            当前显示前 {{ previewedLegacyBoxFiles.length }} 个安装文件。
          </p>
        </div>

        <div v-if="legacyBoxImportResult" class="preview-block">
          <h3>盒子导入结果</h3>
          <p class="hint">{{ legacyBoxImportResult.message }}</p>
          <ul class="compact-list">
            <li v-for="item in legacyBoxImportResult.items" :key="item.moduleId">
              <strong>{{ item.name }}</strong>
              <span>{{ item.message }}</span>
            </li>
          </ul>
        </div>

        <div v-if="legacyBoxStateSyncResult" class="preview-block">
          <h3>游戏实际状态</h3>
          <p class="hint">{{ legacyBoxStateSyncResult.message }}</p>
          <dl class="facts compact-facts">
            <div>
              <dt>已启用</dt>
              <dd>{{ legacyBoxStateSyncResult.enabledModCount }} 个</dd>
            </div>
            <div>
              <dt>部分被覆盖</dt>
              <dd>{{ legacyBoxStateSyncResult.partiallyOverriddenModCount }} 个</dd>
            </div>
            <div>
              <dt>未启用</dt>
              <dd>{{ legacyBoxStateSyncResult.disabledModCount }} 个</dd>
            </div>
            <div>
              <dt>混合覆盖</dt>
              <dd>{{ legacyBoxStateSyncResult.mixedConflictGroupCount }} 组</dd>
            </div>
          </dl>
          <ul v-if="legacyBoxStateSyncResult.mods.length" class="compact-list">
            <li v-for="mod in legacyBoxStateSyncResult.mods" :key="mod.modId">
              <strong>
                {{ installedModName(mod.modId) }} · {{ mod.enabled ? "已启用" : "未启用" }}
              </strong>
              <span>{{ mod.message }}</span>
            </li>
          </ul>
          <ul v-if="legacyBoxStateSyncResult.warnings.length" class="compact-list">
            <li v-for="warning in legacyBoxStateSyncResult.warnings" :key="warning">
              <span>{{ warning }}</span>
            </li>
          </ul>
        </div>

        <div v-if="legacyBoxScan?.warnings.length" class="preview-block">
          <h3>盒子扫描提示</h3>
          <ul class="compact-list">
            <li v-for="warning in legacyBoxScan.warnings" :key="warning">
              <span>{{ warning }}</span>
            </li>
          </ul>
        </div>
      </section>
          </section>
        </div>

        <div v-show="activeView === 'library'" class="workspace-page library-workspace">
          <section class="panel library-panel">
      <div class="preview-block library-preview">
        <ModLibraryTable
          :mods="displayedInstalledMods"
          :all-mods="installedMods"
          :branch-groups="modBranchGroups"
          :game-text-language="gameTextLanguage"
          :installed-mod-count="installedMods.length"
          :categories="modCategories"
          :conflicting-mod-ids="conflictingModIds"
          :conflict-partner-names="conflictPartnerNames"
          :active-mod-action="activeModAction"
          :active-batch-action="activeBatchAction"
          :opening-mod-folder-id="openingModFolderId"
          :metadata-saving-mod-id="metadataSavingModId"
          :metadata-error-mod-id="metadataErrorModId"
          :metadata-error="metadataError"
          :can-reorder="modSort === 'manual' && !reorderingModId && !isUpdatingModOrder"
          :reordering-mod-id="reorderingModId"
          :updating-branch-groups="isUpdatingBranchGroups"
          :studio-covers="studioCovers"
          :capturing-studio-mod-id="capturingStudioModId"
          :studio-batch-progress="studioBatchProgress"
          @update-metadata="saveModMetadata"
          @create-category="openCategoryManager"
          @update-branch-group-category="updateBranchGroupCategory"
          @create-category-for-branch-group="openCategoryManagerForBranchGroup"
          @open-folder="showInstalledModFolder"
          @enable="enableInstalledMod"
          @disable="disableInstalledMod"
          @batch-enable="enableInstalledModsInBatch"
          @batch-disable="disableInstalledModsInBatch"
          @batch-uninstall="uninstallInstalledModsInBatch"
          @create-branch-group="createBranchGroupFromMods"
          @rename-branch-group="renameBranchGroup"
          @ungroup-mods="ungroupInstalledMods"
          @manage-remap="openRemapManager"
          @reorder="reorderModLibraryItem"
          @uninstall="uninstallInstalledMod"
          @capture-studio-cover="captureSingleStudioCover"
          @open-studio-cover="openStudioCoverLightbox"
          @open-mod-card-detail="openModCardDetailModal"
          @batch-capture-studio-covers="captureBatchStudioCovers"
          @cancel-studio-batch-capture="cancelBatchStudioCapture"
        />
      </div>

      <StudioCoverLightbox
        :mod="lightboxStudioMod"
        :cover="lightboxStudioMod ? studioCovers[lightboxStudioMod.id] ?? null : null"
        :capturing="Boolean(lightboxStudioMod && capturingStudioModId === lightboxStudioMod.id)"
        :toggling-enabled="Boolean(lightboxStudioMod && activeModAction === lightboxStudioMod.id)"
        :capture-error="modLibraryError"
        @close="lightboxStudioModId = ''; modLibraryError = ''"
        @recapture="captureSingleStudioCover"
        @delete-cover="deleteSingleStudioCover"
        @enable="enableInstalledMod"
        @disable="disableInstalledMod"
      />

      <ModCardDetailModal
        :mod="detailCardMod"
        :branch-group="detailCardBranchGroup"
        :branch-mods="detailCardBranchMods"
        :categories="modCategories"
        :game-text-language="gameTextLanguage"
        :conflicting-mod-ids="conflictingModIds"
        :conflict-partner-names="conflictPartnerNames"
        :studio-covers="studioCovers"
        :active-mod-action="activeModAction"
        :capturing-studio-mod-id="capturingStudioModId"
        :opening-mod-folder-id="openingModFolderId"
        :busy-global="Boolean(activeBatchAction || studioBatchProgress?.running || isUpdatingBranchGroups)"
        :capture-error="modLibraryError"
        @close="detailCardTarget = null; modLibraryError = ''"
        @enable="enableInstalledMod"
        @disable="disableInstalledMod"
        @uninstall="uninstallInstalledMod"
        @open-folder="showInstalledModFolder"
        @manage-remap="(m) => { detailCardTarget = null; openRemapManager(m); }"
        @capture-studio-cover="captureSingleStudioCover"
        @delete-studio-cover="deleteSingleStudioCover"
      />

      <div v-if="installedModList?.warnings.length" class="preview-block">
        <h3>MOD 库警告</h3>
        <ul class="compact-list">
          <li v-for="warning in installedModList.warnings" :key="warning">
            <span>{{ warning }}</span>
          </li>
        </ul>
      </div>

          </section>
        </div>

        <div v-show="activeView === 'conflicts'" class="workspace-page conflict-workspace">
          <ConflictManagerView
            :conflict-report="conflictReport"
            :mods="installedMods"
            :studio-covers="studioCovers"
            :game-text-language="gameTextLanguage"
            :is-applying="isApplyingConflict"
            :busy-global="Boolean(activeModAction || activeBatchAction || isRefreshingModViews || isApplyingPreset)"
            :error-message="conflictActionError"
            :status-message="conflictActionMessage"
            @apply-order="applyGlobalConflictPriority"
            @manage-remap="openRemapManager"
          />
        </div>

        <div v-show="activeView === 'appearance'" class="workspace-page appearance-workspace-page">
          <AppearanceGalleryView
            :active="activeView === 'appearance'"
            :game-dir-key="gameStatus?.path"
            :mods="installedMods"
            :studio-covers="studioCovers"
            :batch-progress="studioBatchProgress"
            :capturing-mod-id="capturingStudioModId"
            :settle-delay-ms="studioSettleDelayMs"
            :is-launching-game="isLaunchingGame"
            :capture-error="modLibraryError"
            @open-cover="openStudioCoverLightbox"
            @update-settle-delay="updateStudioSettleDelayMs"
            @start-batch-uncaptured="startBatchCaptureAllUncapturedArmor"
            @cancel-batch-capture="cancelBatchStudioCapture"
            @launch-game="launchGame"
          />
        </div>

        <div v-show="activeView === 'agent'" class="workspace-page agent-workspace">
          <FloatingAgentPanel
            :open="activeView === 'agent'"
            :operation-busy="isOperationInProgress"
            @open-panel="activeView = 'agent'"
            @close="activeView = 'library'"
            @open-settings="activeView = 'settings'"
            @workspace-changed="handleAgentWorkspaceChanged"
          />
        </div>
      </div>
    </div>
  </main>
  </div>

  <ModCategoryManager
    :is-open="isCategoryManagerOpen"
    :categories="modCategories"
    :is-busy="isCategoryAction"
    :error="categoryError"
    @close="closeCategoryManager"
    @create="createCategory"
    @rename="renameCategory"
    @delete="deleteCategory"
  />

  <BranchGroupSuggestionDialog
    :is-open="isBranchSuggestionOpen"
    :suggestions="branchGroupSuggestions"
    :is-busy="isUpdatingBranchGroups"
    :error="branchSuggestionError"
    @close="closeBranchSuggestionDialog"
    @confirm="createSuggestedBranchGroups"
  />

  <div v-if="remapDetails" class="dialog-backdrop" role="presentation">
    <section class="confirm-dialog remap-dialog" role="dialog" aria-modal="true" aria-labelledby="remap-dialog-title">
      <div class="remap-dialog-heading">
        <div>
          <h2 id="remap-dialog-title">修改替换模型</h2>
          <p>{{ remapDetails.name }}</p>
        </div>
        <button
          type="button"
          class="dialog-close-button"
          :disabled="isApplyingRemap"
          aria-label="关闭"
          data-tooltip="关闭"
          @click="closeRemapManager()"
        >
          <span aria-hidden="true">&times;</span>
        </button>
      </div>

      <ul v-if="visibleRemapWarnings.length" class="compact-list remap-warnings">
        <li v-for="warning in visibleRemapWarnings" :key="warning"><span>{{ warning }}</span></li>
      </ul>

      <p v-if="remapDetails.enabled" class="hint remap-disabled-hint">
        此 MOD 当前处于启用状态，保存后将自动清理旧槽位、更新改绑并重新启用到新槽位。
      </p>

      <template v-if="selectedRemapGroup">
        <div v-if="remapDetails.groups.length > 1" class="remap-group-tabs" role="tablist" aria-label="选择替换分组">
          <button
            v-for="group in remapDetails.groups"
            :key="group.groupKey"
            type="button"
            role="tab"
            :aria-selected="group.groupKey === selectedRemapGroupKey"
            :class="{ active: group.groupKey === selectedRemapGroupKey }"
            :disabled="isApplyingRemap"
            @click="selectRemapGroup(group.groupKey)"
          >
            {{ group.subKind }} · {{ remapGroupSourceLabel(group) }}
          </button>
        </div>

        <div class="remap-fields simplified-remap-fields">
          <label class="remap-target-search">
            <span>搜索目标</span>
            <input
              v-model="remapTargetSearchQuery"
              type="search"
              :disabled="isApplyingRemap"
              placeholder="名称或模型 ID"
            />
            <small v-if="remapTargetSearchQuery">
              显示 {{ filteredRemapTargets.length }} / {{ selectedRemapGroup.targets.length }} 个目标
            </small>
          </label>

          <div class="remap-target-field">
            <div class="remap-target-label-row">
              <label for="remap-target-select">替换模型</label>
              <div
                v-if="selectedRemapGroup.modelKind === 'armor'"
                class="remap-armor-controls"
              >
                <div
                  class="remap-rank-switch"
                  role="tablist"
                  aria-label="选择防具位阶"
                >
                  <button
                    type="button"
                    role="tab"
                    title="上下位（初阶／进阶）"
                    :aria-selected="remapArmorRank === 'lowHighRank'"
                    :class="{ active: remapArmorRank === 'lowHighRank' }"
                    :disabled="isApplyingRemap"
                    @click="remapArmorRank = 'lowHighRank'"
                  >
                    上下位
                  </button>
                  <button
                    type="button"
                    role="tab"
                    title="大师位（Master）"
                    :aria-selected="remapArmorRank === 'masterRank'"
                    :class="{ active: remapArmorRank === 'masterRank' }"
                    :disabled="isApplyingRemap"
                    @click="remapArmorRank = 'masterRank'"
                  >
                    大师位
                  </button>
                </div>
                <label
                  class="remap-occupied-toggle"
                  title="是否显示已被其它已启用 MOD 替换的防具模型"
                >
                  <input
                    v-model="showEnabledReplacedArmorTargets"
                    type="checkbox"
                    :disabled="isApplyingRemap"
                  />
                  <span>显示已占用模型</span>
                </label>
              </div>
            </div>
            <select
              id="remap-target-select"
              :value="selectedRemapTargetId"
              :disabled="isApplyingRemap"
              @change="updateRemapTarget"
            >
              <option value="">恢复默认</option>
              <option v-for="target in filteredRemapTargets" :key="target.targetId" :value="target.targetId">
                {{ remapTargetOptionLabel(selectedRemapGroup, target.targetId) }}{{
                  selectedRemapGroup.modelKind === "armor" &&
                  enabledReplacedArmorModelIds.has(target.modelId.toLowerCase())
                    ? "（已占用）"
                    : ""
                }}
              </option>
              <option v-if="selectedRemapGroup.allowsManualTarget" :value="MANUAL_SLINGER_TARGET">
                其他飞翔爪编号
              </option>
            </select>
          </div>

          <label v-if="selectedRemapTargetId === MANUAL_SLINGER_TARGET">
            <span>飞翔爪编号</span>
            <input
              :value="manualSlingerTargetId"
              :disabled="isApplyingRemap"
              placeholder="例如 slg106_0000"
              @input="updateManualSlingerTarget"
            />
          </label>
        </div>

        <p v-if="remapError" class="error">{{ remapError }}</p>

        <div class="section-actions">
          <button type="button" class="secondary-button" :disabled="isApplyingRemap" @click="closeRemapManager()">取消</button>
          <button type="button" :disabled="isApplyingRemap" @click="applySelectedRemap">
            {{
              isApplyingRemap
                ? remapDetails.enabled
                  ? "正在重新部署..."
                  : "保存中"
                : remapDetails.enabled
                  ? "保存并重新启用"
                  : "保存修改"
            }}
          </button>
        </div>
      </template>
      <p v-else class="hint">没有可改绑的模型目标。人物语音仅保留识别。</p>
    </section>
  </div>

  <div v-if="duplicateImportRequest" class="dialog-backdrop" role="presentation">
    <section class="confirm-dialog action-confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="duplicate-import-title">
      <div class="remap-dialog-heading">
        <h2 id="duplicate-import-title">发现同名 MOD</h2>
        <button
          type="button"
          class="dialog-close-button"
          :disabled="isInstallingMod || isInstallingArchive"
          aria-label="关闭"
          @click="closeDuplicateImportDialog()"
        ><span aria-hidden="true">&times;</span></button>
      </div>
      <p class="confirmation-message">
        “{{ duplicateImportRequest.existingName }}”已在本地 MOD 库中。是否使用新名称作为独立 MOD 导入？
      </p>
      <label class="duplicate-import-name-field">
        <span>新的 MOD 名称</span>
        <input
          v-model="duplicateImportName"
          type="text"
          maxlength="120"
          :disabled="isInstallingMod || isInstallingArchive"
          @keydown.enter.prevent="confirmDuplicateImport"
        />
      </label>
      <p v-if="duplicateImportError" class="error">{{ duplicateImportError }}</p>
      <div class="section-actions">
        <button type="button" class="secondary-button" :disabled="isInstallingMod || isInstallingArchive" @click="closeDuplicateImportDialog()">取消</button>
        <button type="button" :disabled="isInstallingMod || isInstallingArchive" @click="confirmDuplicateImport">
          {{ isInstallingMod || isInstallingArchive ? "导入中" : "改名导入" }}
        </button>
      </div>
    </section>
  </div>

  <div
    v-if="confirmationRequest"
    class="dialog-backdrop confirmation-backdrop"
    role="presentation"
    @mousedown.self="finishConfirmation(false)"
  >
    <section
      class="confirm-dialog action-confirm-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="action-confirm-title"
      tabindex="-1"
      @keydown.esc.prevent="finishConfirmation(false)"
    >
      <div class="remap-dialog-heading">
        <h2 id="action-confirm-title">{{ confirmationRequest.title }}</h2>
        <button type="button" class="dialog-close-button" aria-label="关闭" @click="finishConfirmation(false)">
          <span aria-hidden="true">&times;</span>
        </button>
      </div>
      <p class="confirmation-message">{{ confirmationRequest.message }}</p>
      <ul v-if="confirmationRequest.details?.length" class="compact-list confirmation-details">
        <li v-for="detail in confirmationRequest.details" :key="detail">{{ detail }}</li>
      </ul>
      <div v-if="confirmationRequest.conflicts?.length" class="enable-conflict-list">
        <details v-for="conflict in confirmationRequest.conflicts" :key="conflict.modId">
          <summary>
            <strong>{{ conflict.name }}</strong>
            <span>{{ conflict.conflictFiles.length }} 个冲突文件</span>
          </summary>
          <ul>
            <li v-for="file in conflict.conflictFiles" :key="file">{{ file }}</li>
          </ul>
        </details>
      </div>
      <div class="section-actions">
        <button ref="confirmationCancelButton" type="button" class="secondary-button" @click="finishConfirmation(false)">
          {{ confirmationRequest.cancelLabel ?? "暂不操作" }}
        </button>
        <button
          type="button"
          :class="{ danger: confirmationRequest.tone === 'danger' }"
          @click="finishConfirmation(true)"
        >
          {{ confirmationRequest.confirmLabel }}
        </button>
      </div>
    </section>
  </div>

  <div v-if="isDragActive" class="drag-overlay">
    <div>
      <strong>{{ isHandlingDrop ? "正在处理导入" : "释放以导入 MOD" }}</strong>
      <span>支持单个 MOD 文件夹，或多个 .zip / .7z / .rar 压缩包</span>
    </div>
  </div>
  <div v-if="pendingDropPaths.length" class="dialog-backdrop" role="presentation">
    <section class="confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="drop-confirm-title">
      <div class="remap-dialog-heading">
        <h2 id="drop-confirm-title">确认导入 {{ pendingDropPaths.length > 1 ? "压缩包" : "MOD" }}</h2>
        <button type="button" class="dialog-close-button" aria-label="关闭" @click="cancelDroppedImport">
          <span aria-hidden="true">&times;</span>
        </button>
      </div>
      <p v-if="pendingDropPaths.length === 1">是否导入以下文件夹或压缩包？</p>
      <p v-else>已选择 {{ pendingDropPaths.length }} 个压缩包。可取消勾选不需要导入的项目，随后将按顺序处理。</p>
      <div class="pending-import-list">
        <label v-for="path in pendingDropPaths" :key="path">
          <input v-model="selectedPendingDropPaths" type="checkbox" :value="path" />
          <span>{{ path }}</span>
        </label>
      </div>
      <div class="section-actions">
        <button type="button" class="secondary-button" @click="cancelDroppedImport">取消</button>
        <button type="button" :disabled="!selectedPendingDropPaths.length" @click="confirmDroppedImport">
          {{ pendingDropPaths.length > 1 ? `导入所选 ${selectedPendingDropPaths.length} 个` : "确认导入" }}
        </button>
      </div>
    </section>
  </div>
  <div
    v-if="pendingPresetPlan"
    class="dialog-backdrop"
    @click.self="closePendingPresetDialog"
  >
    <section
      class="confirm-dialog preset-apply-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="preset-apply-title"
    >
      <div class="remap-dialog-heading">
        <div>
          <h2 id="preset-apply-title">应用预设：{{ pendingPresetPlan.presetName }}</h2>
          <p>{{ pendingPresetPlan.message }}</p>
        </div>
        <button
          type="button"
          class="dialog-close-button"
          :disabled="isApplyingPreset"
          aria-label="关闭"
          @click="closePendingPresetDialog"
        >
          <span aria-hidden="true">&times;</span>
        </button>
      </div>

      <label class="preset-confirm-remap-toggle">
        <input
          type="checkbox"
          :checked="pendingPresetIncludeRemaps"
          :disabled="isApplyingPreset"
          @change="togglePendingPresetRemaps"
        />
        <span>本次切换同步模型改绑配置（默认仅切换启用状态与冲突顺序）</span>
      </label>

      <div class="preset-plan-summary">
        <span>禁用 {{ pendingPresetPlan.toDisableCount }} 个</span>
        <span>启用 {{ pendingPresetPlan.toEnableCount }} 个</span>
        <span v-if="pendingPresetPlan.includeModelRemaps">
          同步改绑 {{ pendingPresetPlan.toRemapCount }} 个
        </span>
        <span>保持不变 {{ pendingPresetPlan.unchangedEnabledCount }} 个</span>
      </div>

      <details v-if="pendingPresetPlan.toDisableNames.length" class="preset-plan-list">
        <summary>将禁用的 MOD（{{ pendingPresetPlan.toDisableNames.length }}）</summary>
        <ul>
          <li v-for="name in pendingPresetPlan.toDisableNames" :key="name">{{ name }}</li>
        </ul>
      </details>

      <details v-if="pendingPresetPlan.toEnableNames.length" class="preset-plan-list">
        <summary>将启用的 MOD（{{ pendingPresetPlan.toEnableNames.length }}）</summary>
        <ul>
          <li v-for="name in pendingPresetPlan.toEnableNames" :key="name">{{ name }}</li>
        </ul>
      </details>

      <details v-if="pendingPresetPlan.toRemapNames.length" class="preset-plan-list">
        <summary>将同步改绑的 MOD（{{ pendingPresetPlan.toRemapNames.length }}）</summary>
        <ul>
          <li v-for="name in pendingPresetPlan.toRemapNames" :key="name">{{ name }}</li>
        </ul>
      </details>

      <ul v-if="pendingPresetPlan.warnings.length" class="compact-list remap-warnings">
        <li v-for="warning in pendingPresetPlan.warnings" :key="warning">
          <span>{{ warning }}</span>
        </li>
      </ul>

      <div class="section-actions">
        <button
          type="button"
          class="secondary-button"
          :disabled="isApplyingPreset"
          @click="closePendingPresetDialog"
        >
          取消
        </button>
        <button
          type="button"
          :disabled="isApplyingPreset"
          @click="confirmApplyPreset"
        >
          {{ isApplyingPreset ? "切换中..." : "确认切换" }}
        </button>
      </div>
    </section>
  </div>

  <p v-if="dragError" class="drag-error">{{ dragError }}</p>
</template>

<style scoped>
.app-frame {
  display: flex;
  height: 100vh;
  width: 100vw;
  flex-direction: column;
  overflow: hidden;
  background: var(--ui-canvas);
}

.app-shell {
  display: grid;
  flex: 1 1 auto;
  min-height: 0;
  height: calc(100vh - 34px);
  grid-template-columns: 220px minmax(0, 1fr);
  overflow: hidden;
  background: var(--ui-canvas);
}

.app-workspace {
  display: block;
  height: 100%;
  width: 100%;
  max-width: calc(100vw - 220px);
  min-width: 0;
  min-height: 0;
  overflow: auto;
}

.app-workspace.agent-view-active {
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.topbar-compact-button {
  min-height: 32px;
  height: 32px;
  padding: 0 10px;
  font-size: 0.78rem;
  white-space: nowrap;
}

.workspace-content {
  width: 100%;
  max-width: 100%;
  min-width: 0;
  min-height: 0;
  padding: 18px 22px 40px;
  overflow: visible;
}

.workspace-content.library-content {
  padding: 0 0 44px;
}

.workspace-content.appearance-content {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  padding: 14px 18px 0;
}

.workspace-page.appearance-workspace-page {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  flex-direction: column;
  max-width: none;
  width: 100%;
  margin: 0;
}

.workspace-content.agent-content {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  flex-direction: column;
  padding: 14px 18px 18px;
  overflow: hidden;
}

.workspace-page {
  width: 100%;
  max-width: 1180px;
  min-width: 0;
  margin: 0 auto;
}

.workspace-page.agent-workspace {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  max-width: 1040px;
  flex-direction: column;
}

.workspace-page.library-workspace {
  max-width: none;
  margin: 0;
}

.library-panel {
  padding: 0;
  border: 0;
  border-radius: 0;
  box-shadow: none;
}

.library-preview {
  gap: 0;
  margin-top: 0;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
}

.library-controls {
  display: grid;
  gap: 10px;
  padding: 15px 20px 10px;
  border-bottom: 1px solid var(--ui-border);
}

.library-preview :deep(.mod-table-region) {
  margin-top: 0;
}

.library-preview :deep(.batch-toolbar),
.library-preview :deep(.mod-table-scroll) {
  border-right: 0;
  border-left: 0;
  border-radius: 0;
}

h1,
h2,
p {
  margin: 0;
}

h1 {
  color: #17211f;
  font-size: 2.25rem;
  line-height: 1.1;
}

h2 {
  color: #17211f;
  font-size: 1.05rem;
  line-height: 1.3;
}

.status-pill {
  min-width: 88px;
  padding: 6px 12px;
  border: 1px solid #ccd8d4;
  border-radius: 999px;
  color: #435650;
  background: #ffffff;
  font-size: 0.85rem;
  font-weight: 700;
  text-align: center;
}

.status-pill.success {
  border-color: #a6d8bd;
  color: #17613f;
  background: #e8f6ee;
}

.status-pill.warning {
  border-color: #f1cf8a;
  color: #7a4d00;
  background: #fff7e6;
}

.panel {
  min-width: 0;
  padding: 22px;
  border: 1px solid #d9e2df;
  border-radius: 8px;
  background: #ffffff;
  box-shadow: 0 8px 24px rgba(34, 47, 62, 0.05);
}

.panel + .panel {
  margin-top: 18px;
}

.panel.secondary {
  box-shadow: none;
}

.panel-heading {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
}

.panel-heading p {
  margin-top: 8px;
  color: #52645f;
}

.panel-heading.compact {
  align-items: center;
}

.game-text-language-control {
  display: grid;
  min-width: 180px;
  gap: 6px;
  color: #52645f;
  font-size: 0.8rem;
}

.game-text-language-control select {
  min-height: 40px;
  padding: 0 34px 0 10px;
  border: 1px solid #bdccc7;
  border-radius: 4px;
  color: #203b34;
  background: #ffffff;
  font: inherit;
}

.settings-inline-error {
  margin-top: 12px;
}

.path-form {
  display: grid;
  gap: 10px;
  margin-top: 24px;
}

.compact-path-form {
  margin-top: 14px;
}

.legacy-box-import {
  margin-top: 28px;
  padding-top: 22px;
  border-top: 1px solid #dfe8e4;
}

label,
dt {
  color: #61756f;
  font-size: 0.86rem;
  font-weight: 600;
}

h3 {
  margin: 0;
  color: #17211f;
  font-size: 0.95rem;
  line-height: 1.3;
}

.path-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) repeat(2, auto);
  gap: 10px;
}

input:not([type="checkbox"]):not([type="radio"]),
select {
  width: 100%;
  min-height: 42px;
  padding: 0 12px;
  border: 1px solid #cbd8d4;
  border-radius: 6px;
  color: #17211f;
  background: #fbfdfc;
  font: inherit;
}

input[type="checkbox"],
input[type="radio"] {
  width: 16px;
  height: 16px;
  min-height: 16px;
  margin: 0;
  padding: 0;
  border: 0;
  background: transparent;
  flex-shrink: 0;
  accent-color: #c96442;
}

button {
  min-height: 42px;
  padding: 0 16px;
  border: 1px solid #1d6f55;
  border-radius: 6px;
  color: #ffffff;
  background: #24745b;
  font: inherit;
  font-weight: 700;
  cursor: pointer;
}

button:disabled {
  border-color: #aebbb7;
  color: #61756f;
  background: #e8eeec;
  cursor: not-allowed;
}

.secondary-button {
  min-height: 34px;
  padding: 0 12px;
  border-color: #cbd8d4;
  color: #24745b;
  background: #ffffff;
}

.danger-button {
  border-color: #e4b5ae;
  color: #b42318;
}

.facts {
  display: grid;
  gap: 0;
  margin: 24px 0 0;
}

.facts div {
  display: grid;
  grid-template-columns: 112px minmax(0, 1fr);
  gap: 18px;
  padding: 12px 0;
  border-top: 1px solid #edf1f0;
}

.facts.compact-facts {
  margin-top: 18px;
}

dd {
  min-width: 0;
  margin: 0;
  color: #17211f;
  font-weight: 700;
  overflow-wrap: anywhere;
}

.error {
  margin-top: 14px;
  color: #b42318;
}

.hint {
  margin-top: 8px;
  color: #61756f;
  font-size: 0.88rem;
}

.notice {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 12px;
  align-items: center;
  margin-top: 18px;
  padding: 14px;
  border-radius: 6px;
}

.warning-notice {
  border: 1px solid #f1cf8a;
  color: #7a4d00;
  background: #fff7e6;
}

.success-notice {
  border: 1px solid #a6d8bd;
  color: #17613f;
  background: #e8f6ee;
}

.preview-block {
  display: grid;
  gap: 10px;
  margin-top: 20px;
}

.section-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.section-actions {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
  justify-content: flex-end;
}

.selection-count {
  color: #52645f;
  font-size: 0.84rem;
  font-weight: 700;
}

.file-preview,
.compact-list,
.mod-list,
.conflict-list,
.candidate-list,
.model-replacement-list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.file-preview li,
.compact-list li,
.mod-list > li,
.conflict-list > li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(160px, 0.55fr);
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid #edf1f0;
  border-radius: 6px;
  background: #fbfdfc;
}

.candidate-list li {
  padding: 0;
  border: 1px solid #edf1f0;
  border-radius: 6px;
  background: #fbfdfc;
}

.candidate-list .candidate-choice {
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr);
  gap: 10px;
  align-items: center;
  padding: 12px;
  cursor: pointer;
}

.candidate-list .candidate-choice > input {
  width: 18px;
  min-height: 18px;
  margin: 0;
  padding: 0;
  accent-color: #24745b;
}

.candidate-list .candidate-choice > span {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.candidate-list strong,
.candidate-list small {
  overflow-wrap: anywhere;
}

.candidate-list small {
  color: #61756f;
}

.candidate-import-options {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 12px 18px;
  margin-bottom: 12px;
}

.candidate-selection-section,
.extra-files-section {
  scroll-margin-top: 84px;
  outline: none;
}

.candidate-selection-section:focus-visible,
.extra-files-section:focus-visible {
  box-shadow: 0 0 0 2px #d4b99d;
}

.extra-files-list {
  display: grid;
  gap: 8px;
  margin: 10px 0 0;
  padding: 0;
  list-style: none;
  max-height: 360px;
  overflow: auto;
}

.extra-files-list li {
  border: 1px solid #e4ddd2;
  border-radius: 8px;
  background: #fbfaf7;
}

.extra-file-choice {
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr);
  align-items: start;
  gap: 10px;
  padding: 10px 12px;
  cursor: pointer;
}

.extra-file-choice > input[type="checkbox"] {
  width: 16px;
  height: 16px;
  min-height: 16px;
  margin: 2px 0 0;
  padding: 0;
  border: 0;
  background: transparent;
  accent-color: #c96442;
}

.extra-file-body {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.extra-file-top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.extra-file-top strong {
  color: #2c2824;
  font-size: 0.86rem;
  word-break: break-all;
}

.extra-file-category {
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 0.72rem;
  border: 1px solid #d7cfc3;
  background: #f3efe8;
  color: #5e554a;
  white-space: nowrap;
}

.extra-file-category.cat-gameRootLoader {
  border-color: #b8d8c9;
  background: #edf7f0;
  color: #227354;
}

.extra-file-category.cat-unknownExtra {
  border-color: #ead5aa;
  background: #fff8e8;
  color: #8d621e;
}

.extra-file-target {
  color: #6f665b;
  font-size: 0.76rem;
  word-break: break-all;
}

.extra-file-reason {
  color: #534c44;
  font-size: 0.78rem;
  line-height: 1.4;
}

.candidate-mode-control,
.candidate-selection-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.candidate-mode-control label {
  display: flex;
  align-items: center;
  gap: 6px;
}

.group-name-field,
.branch-name-field {
  display: grid;
  gap: 5px;
  color: #536861;
  font-size: 0.82rem;
}

.group-name-field {
  min-width: min(320px, 100%);
}

.branch-name-field {
  grid-template-columns: auto minmax(180px, 320px);
  align-items: center;
  padding: 0 12px 12px 42px;
}

.branch-name-field input {
  min-width: 0;
}

.legacy-box-table-wrap {
  max-height: 520px;
  overflow: auto;
  border: 1px solid #dfe8e4;
  border-radius: 6px;
}

.legacy-box-table {
  width: 100%;
  min-width: 820px;
  border-collapse: collapse;
  table-layout: fixed;
}

.legacy-box-table th,
.legacy-box-table td {
  padding: 10px 12px;
  border-bottom: 1px solid #e7eeeb;
  color: #334b44;
  font-size: 0.87rem;
  text-align: left;
  vertical-align: middle;
}

.legacy-box-table th {
  position: sticky;
  top: 0;
  z-index: 1;
  color: #52645f;
  background: #f6faf8;
  font-weight: 700;
}

.legacy-box-table th:nth-child(1),
.legacy-box-table td:nth-child(1) {
  width: 56px;
  text-align: center;
}

.legacy-box-table th:nth-child(2) {
  width: 35%;
}

.legacy-box-table th:nth-child(3) {
  width: 15%;
}

.legacy-box-table th:nth-child(4) {
  width: 25%;
}

.legacy-box-table tr:last-child td {
  border-bottom: 0;
}

.legacy-box-table tbody tr {
  cursor: pointer;
}

.legacy-box-table tbody tr:hover,
.legacy-box-table tbody tr.selected {
  background: #f2f8f5;
}

.legacy-box-table td strong,
.legacy-box-table td small {
  display: block;
  min-width: 0;
  overflow-wrap: anywhere;
}

.legacy-box-table td small {
  margin-top: 3px;
  color: #61756f;
}

.legacy-box-checkbox {
  width: 18px;
  min-height: 18px;
  margin: 0;
  padding: 0;
  accent-color: #24745b;
}

.legacy-box-status {
  display: inline-block;
  color: #52645f;
  font-weight: 700;
}

.legacy-box-status.success {
  color: #17613f;
}

.legacy-box-status.warning {
  color: #a15c00;
}

.legacy-box-status.neutral {
  color: #52645f;
}

.legacy-box-file-preview {
  max-height: 320px;
  overflow: auto;
}

.icon-button {
  display: grid;
  width: 32px;
  min-height: 32px;
  padding: 0;
  place-items: center;
  border-color: #cbd8d4;
  color: #24745b;
  background: #ffffff;
  line-height: 1;
}

.model-replacement-list li {
  display: grid;
  gap: 2px;
  padding: 10px 12px;
  border-left: 3px solid #72a995;
  background: #f2f8f5;
}

.model-replacement-list strong,
.model-replacement-list span,
.model-replacement-list small {
  min-width: 0;
  overflow-wrap: anywhere;
}

.model-replacement-list span {
  color: #334b44;
}

.model-replacement-list small {
  color: #61756f;
}

.model-replacement-list.compact {
  width: 100%;
  margin-top: 8px;
}

.model-replacement-list.compact li {
  padding: 8px 10px;
}

.compact-list li {
  grid-template-columns: minmax(0, 1fr) auto;
}

.mod-list > li {
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
}

.conflict-list > li {
  grid-template-columns: 1fr;
}

.mod-list > li > div {
  display: flex;
  min-width: 0;
  gap: 10px;
  align-items: center;
  flex-wrap: wrap;
}

.mod-list > li > .mod-summary {
  display: grid;
  gap: 2px;
}

.installed-file-details {
  width: 100%;
  margin-top: 6px;
}

.installed-file-details summary {
  width: fit-content;
  color: #345b50;
  cursor: pointer;
}

.installed-file-preview {
  max-height: 240px;
  margin-top: 8px;
  overflow: auto;
}

.mod-list li span {
  min-width: 0;
  color: #52645f;
  overflow-wrap: anywhere;
}

.conflict-list ul {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.conflict-list ul li {
  display: flex;
  gap: 10px;
  align-items: center;
  justify-content: space-between;
  min-width: 0;
}

.file-preview span,
.file-preview strong,
.compact-list span,
.compact-list strong,
.mod-list strong,
.conflict-list span,
.conflict-list strong {
  min-width: 0;
  overflow-wrap: anywhere;
}

.file-preview span,
.compact-list span {
  color: #52645f;
}

.file-preview strong,
.compact-list strong {
  color: #17211f;
}

.conflict-workspace {
  width: min(1180px, 100%);
  min-height: 0;
  margin: 0 auto;
  padding: 0;
}

.conflict-layout {
  display: grid;
  grid-template-columns: minmax(260px, 0.38fr) minmax(0, 1fr);
  min-height: 560px;
  border: 1px solid #d9e2df;
  border-radius: 8px;
  background: #ffffff;
}

.conflict-sidebar {
  padding: 20px;
  border-right: 1px solid #d9e2df;
  background: #f7faf8;
}

.conflict-sidebar-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.conflict-sidebar-heading span {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 1px solid #cbd8d4;
  border-radius: 50%;
  color: #17613f;
  background: #ffffff;
  font-size: 0.82rem;
  font-weight: 700;
}

.conflict-group-list,
.conflict-order-list {
  display: grid;
  gap: 8px;
  margin: 18px 0 0;
  padding: 0;
  list-style: none;
}

.conflict-group-button {
  display: grid;
  width: 100%;
  min-height: 0;
  gap: 4px;
  padding: 12px;
  border-color: #d9e2df;
  color: #17211f;
  background: #ffffff;
  text-align: left;
}

.conflict-group-button span {
  color: #61756f;
  font-size: 0.82rem;
  font-weight: 400;
  overflow-wrap: anywhere;
}

.conflict-group-button.selected {
  border-color: #24745b;
  background: #e8f6ee;
}

.conflict-detail {
  min-width: 0;
  padding: 28px;
}

.conflict-order-list li {
  display: grid;
  grid-template-columns: 34px minmax(0, 1fr) auto;
  gap: 12px;
  align-items: center;
  padding: 12px;
  border: 1px solid #edf1f0;
  border-radius: 6px;
  background: #fbfdfc;
}

.shared-model-targets {
  display: grid;
  gap: 6px;
  margin-top: 18px;
  padding: 12px;
  border-left: 3px solid #b98929;
  background: #fff9ed;
}

.shared-model-targets strong {
  color: #7a4d00;
  font-size: 0.82rem;
}

.shared-model-targets span {
  color: #5f4a24;
  font-size: 0.86rem;
  overflow-wrap: anywhere;
}

.conflict-file-details {
  margin-top: 14px;
  border: 1px solid #d9e2df;
  border-radius: 6px;
  background: #fbfdfc;
}

.conflict-file-details summary {
  padding: 11px 12px;
  color: #315e52;
  cursor: pointer;
  font-size: 0.86rem;
  font-weight: 700;
}

.conflict-file-details ul {
  display: grid;
  gap: 5px;
  max-height: 240px;
  margin: 0;
  padding: 0 12px 12px 30px;
  overflow: auto;
  color: #52645f;
  font-family: Consolas, "Courier New", monospace;
  font-size: 0.78rem;
}

.conflict-file-details li {
  overflow-wrap: anywhere;
}

.conflict-order-list li > div:nth-child(2) {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.conflict-order-list li span {
  color: #52645f;
  overflow-wrap: anywhere;
}

.conflict-order-number {
  display: grid;
  width: 28px;
  height: 28px;
  place-items: center;
  border: 1px solid #cbd8d4;
  border-radius: 50%;
  color: #17613f;
  background: #ffffff;
  font-size: 0.82rem;
  font-weight: 700;
}

.drag-overlay {
  position: fixed;
  z-index: 10;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(18, 69, 52, 0.25);
  pointer-events: none;
}

.drag-overlay > div {
  display: grid;
  min-width: min(460px, 100%);
  gap: 8px;
  padding: 28px;
  border: 2px dashed #24745b;
  border-radius: 8px;
  color: #17613f;
  background: #ffffff;
  text-align: center;
}

.drag-overlay span {
  color: #52645f;
}

.dialog-backdrop {
  position: fixed;
  z-index: 20;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(23, 33, 31, 0.38);
}

.confirm-dialog {
  display: grid;
  width: min(520px, 100%);
  gap: 14px;
  padding: 24px;
  border: 1px solid #d9e2df;
  border-radius: 8px;
  background: #ffffff;
  box-shadow: 0 20px 60px rgba(23, 33, 31, 0.18);
}

.confirm-dialog p {
  color: #52645f;
}

.confirm-dialog > strong {
  padding: 10px 12px;
  border: 1px solid #edf1f0;
  border-radius: 6px;
  background: #fbfdfc;
  overflow-wrap: anywhere;
}

.confirmation-backdrop {
  z-index: 30;
}

.action-confirm-dialog {
  max-height: calc(100vh - 48px);
  overflow: auto;
  outline: none;
}

.confirmation-message {
  white-space: pre-line;
}

.duplicate-import-name-field {
  display: grid;
  gap: 6px;
  color: #334b44;
  font-weight: 700;
}

.duplicate-import-name-field input {
  width: 100%;
  min-width: 0;
  padding: 9px 10px;
  border: 1px solid #b9ccc5;
  border-radius: 5px;
  color: #17211f;
  background: #ffffff;
  font: inherit;
}

.confirmation-details {
  display: grid;
  gap: 6px;
  margin: 0;
  padding-left: 20px;
  color: #52645f;
}

.confirmation-details li::marker {
  color: #24745b;
}

.enable-conflict-list {
  display: grid;
  max-height: min(360px, 48vh);
  overflow: auto;
  border-top: 1px solid #e1e9e6;
}

.enable-conflict-list details {
  border-bottom: 1px solid #e1e9e6;
}

.enable-conflict-list summary {
  display: flex;
  min-height: 44px;
  gap: 12px;
  align-items: center;
  justify-content: space-between;
  padding: 8px 4px;
  color: #334b44;
  cursor: pointer;
}

.enable-conflict-list summary strong {
  overflow-wrap: anywhere;
}

.enable-conflict-list summary span {
  flex: none;
  color: #8a5a13;
  font-size: 0.76rem;
  font-weight: 700;
}

.enable-conflict-list ul {
  display: grid;
  gap: 5px;
  margin: 0;
  padding: 4px 8px 12px 24px;
  color: #52645f;
  font-size: 0.76rem;
}

.enable-conflict-list li {
  overflow-wrap: anywhere;
}

button.danger {
  border-color: #b9493b;
  color: #ffffff;
  background: #b9493b;
}

button.danger:hover {
  border-color: #943a2f;
  background: #943a2f;
}

.remap-dialog {
  width: min(620px, 100%);
  max-height: calc(100vh - 48px);
  overflow: auto;
}

.remap-dialog-heading {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.remap-dialog-heading > div {
  display: grid;
  gap: 5px;
}

.remap-dialog-heading p {
  color: #52645f;
}

.dialog-close-button {
  position: relative;
  display: inline-grid;
  width: 34px;
  height: 34px;
  min-height: 34px;
  padding: 0;
  flex: 0 0 34px;
  place-items: center;
  border-color: #cbd8d4;
  color: #435650;
  background: #ffffff;
  font-size: 1.25rem;
}

.remap-fields {
  display: grid;
  grid-template-columns: 1fr;
  gap: 12px;
}

.remap-fields label {
  display: grid;
  min-width: 0;
  gap: 5px;
}

.remap-fields label > span {
  color: #61756f;
  font-size: 0.76rem;
  font-weight: 700;
}

.remap-target-search small {
  color: #61756f;
  font-size: 0.74rem;
}

.remap-group-tabs {
  display: flex;
  gap: 6px;
  overflow-x: auto;
  padding-bottom: 2px;
}

.remap-group-tabs button {
  min-height: 34px;
  padding: 0 10px;
  flex: 0 0 auto;
  border: 1px solid #cbd8d4;
  border-radius: 5px;
  color: #52645f;
  background: #ffffff;
  font: inherit;
  font-size: 0.78rem;
}

.remap-group-tabs button.active {
  border-color: #24745b;
  color: #17613f;
  background: #edf5f1;
}

.remap-warnings li {
  grid-template-columns: minmax(0, 1fr);
  border-color: #f1cf8a;
  color: #7a4d00;
  background: #fff7e6;
}

.remap-disabled-hint {
  padding: 9px 11px;
  border-left: 3px solid #c48a2c;
  color: #694800;
  background: #fff8e8;
}

.drag-error {
  position: fixed;
  z-index: 11;
  right: 20px;
  bottom: 20px;
  max-width: min(420px, calc(100vw - 40px));
  margin: 0;
  padding: 12px;
  border: 1px solid #e4b5ae;
  border-radius: 6px;
  color: #b42318;
  background: #ffffff;
}

/* 暗色桌面外观只作用于 App 自己管理的页面容器；组件内部由各组件独立维护。 */
.app-workspace,
.workspace-content,
.library-panel {
  background: var(--ui-canvas);
}

h1,
h2,
h3 {
  color: var(--ui-text);
}

h1 {
  font-size: 1.15rem;
}

h2 {
  font-size: 0.96rem;
  font-weight: 630;
}

h3 {
  font-size: 0.84rem;
  font-weight: 620;
}

.panel {
  padding: 18px;
  border-color: var(--ui-border);
  border-radius: var(--ui-radius);
  background: #171719;
  box-shadow: none;
}

.panel + .panel {
  margin-top: 12px;
}

.panel.secondary {
  background: #171719;
}

.panel-heading {
  align-items: center;
  gap: 14px;
}

.panel-heading p,
.hint,
.selection-count,
.remap-dialog-heading p,
.remap-target-search small {
  color: var(--ui-dim);
  font-size: 0.78rem;
}

label,
dt,
.game-text-language-control,
.remap-fields label > span {
  color: var(--ui-muted);
  font-size: 0.78rem;
}

input:not([type="checkbox"]):not([type="radio"]),
select {
  min-height: 34px;
  padding: 0 10px;
  border-color: var(--ui-border-strong);
  border-radius: 5px;
  color: var(--ui-text-soft);
  background: #171719;
  font-size: 0.82rem;
}

input::placeholder {
  color: #5d5c64;
}

button {
  min-height: 30px;
  padding: 0 10px;
  border-color: #665bc0;
  border-radius: 5px;
  color: #f5f3ff;
  background: #5f54b8;
  font-size: 0.78rem;
  font-weight: 580;
}

button:hover:not(:disabled) {
  border-color: #8174df;
  background: #6e62c9;
}

button:disabled {
  border-color: #34343a;
  color: #65646c;
  background: #202023;
}

.secondary-button,
.text-button,
.dialog-close-button,
.remap-group-tabs button {
  border-color: var(--ui-border-strong);
  color: var(--ui-text-soft);
  background: var(--ui-surface);
}

.secondary-button:hover:not(:disabled),
.text-button:hover:not(:disabled),
.dialog-close-button:hover:not(:disabled),
.remap-group-tabs button:hover:not(:disabled) {
  border-color: #55545c;
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

.danger-button,
button.danger {
  border-color: rgba(232, 120, 115, 0.4);
  color: #f0a09b;
  background: var(--ui-red-soft);
}

.danger-button:hover:not(:disabled),
button.danger:hover:not(:disabled) {
  border-color: rgba(232, 120, 115, 0.65);
  color: #ffc0bc;
  background: rgba(232, 120, 115, 0.16);
}

.path-form {
  gap: 7px;
  margin-top: 18px;
}

.path-row,
.section-actions {
  gap: 7px;
}

.legacy-box-import {
  margin-top: 20px;
  padding-top: 18px;
  border-top-color: var(--ui-border);
}

.facts {
  margin-top: 16px;
  border-color: var(--ui-border);
}

.facts div {
  min-height: 38px;
  border-color: var(--ui-border);
}

.facts dt,
.facts dd {
  padding: 9px 10px;
  overflow-wrap: anywhere;
}

.facts dt {
  color: var(--ui-dim);
  background: #151517;
}

.facts dd {
  color: var(--ui-text-soft);
  background: #19191b;
}

.status-pill {
  min-width: 72px;
  padding: 4px 8px;
  border-color: var(--ui-border-strong);
  border-radius: 10px;
  color: var(--ui-muted);
  background: var(--ui-surface);
  font-size: 0.73rem;
}

.status-pill.success {
  border-color: rgba(85, 196, 141, 0.28);
  color: var(--ui-green);
  background: var(--ui-green-soft);
}

.status-pill.warning {
  border-color: rgba(229, 189, 95, 0.3);
  color: var(--ui-yellow);
  background: var(--ui-yellow-soft);
}

.notice,
.preview-block,
.candidate-list > li {
  border-color: var(--ui-border);
  border-radius: var(--ui-radius);
  background: #171719;
}

.preview-block {
  padding: 14px;
}

.success-notice {
  border-color: rgba(85, 196, 141, 0.3);
  background: var(--ui-green-soft);
}

.warning-notice,
.remap-disabled-hint,
.remap-warnings li {
  border-color: rgba(229, 189, 95, 0.32);
  color: #d8b45c;
  background: var(--ui-yellow-soft);
}

.error,
.drag-error {
  border-color: rgba(232, 120, 115, 0.35);
  color: #ee918c;
  background: var(--ui-red-soft);
}

.file-preview,
.compact-list,
.model-replacement-list,
.legacy-box-table-wrap {
  border-color: var(--ui-border);
  background: #171719;
}

.file-preview li,
.compact-list li,
.model-replacement-list li {
  border-color: var(--ui-border);
  color: var(--ui-muted);
  background: #19191b;
}

.file-preview strong,
.compact-list strong,
.model-replacement-list strong {
  color: var(--ui-text-soft);
}

.legacy-box-table th {
  border-color: var(--ui-border);
  color: var(--ui-dim);
  background: #141416;
}

.legacy-box-table td {
  border-color: #25252a;
  color: var(--ui-text-soft);
}

.legacy-box-table tbody tr:hover,
.legacy-box-table tbody tr.selected {
  background: var(--ui-accent-soft);
}

.candidate-mode-control,
.candidate-choice,
.branch-name-field,
.group-name-field {
  border-color: var(--ui-border);
  color: var(--ui-text-soft);
  background: #19191b;
}

.library-panel {
  padding: 0;
  border: 0;
  border-radius: 0;
}

.library-controls {
  gap: 8px;
}

.library-controls > .section-title-row {
  min-height: 32px;
  align-items: center;
}

.library-controls > .section-title-row h3 {
  font-size: 0.95rem;
}

.library-title-copy {
  display: flex;
  min-width: 0;
  align-items: baseline;
  gap: 10px;
}

.library-title-copy h2 {
  margin: 0;
  font-size: 1.05rem;
}

.library-title-copy span {
  color: var(--ui-dim);
  font-size: 0.78rem;
}

.library-preview :deep(.batch-toolbar),
.library-preview :deep(.mod-table-scroll) {
  border-color: var(--ui-border);
}

.conflict-layout {
  border-color: var(--ui-border);
  border-radius: var(--ui-radius);
  background: #171719;
}

.conflict-sidebar {
  padding: 16px;
  border-right-color: var(--ui-border);
  background: #151517;
}

.conflict-sidebar-heading span,
.conflict-order-number {
  border-color: rgba(136, 120, 242, 0.38);
  color: #d7d1ff;
  background: var(--ui-accent-soft);
}

.conflict-group-button {
  padding: 10px;
  border-color: transparent;
  color: var(--ui-text-soft);
  background: transparent;
}

.conflict-group-button:hover:not(:disabled) {
  border-color: var(--ui-border);
  color: var(--ui-text);
  background: var(--ui-surface);
}

.conflict-group-button.selected {
  border-color: rgba(136, 120, 242, 0.4);
  color: var(--ui-text);
  background: var(--ui-accent-soft);
}

.conflict-group-button span,
.conflict-order-list li span {
  color: var(--ui-muted);
}

.conflict-detail {
  padding: 22px;
}

.conflict-order-list li,
.conflict-file-details {
  border-color: var(--ui-border);
  background: #19191b;
}

.shared-model-targets {
  border-left-color: var(--ui-yellow);
  background: var(--ui-yellow-soft);
}

.shared-model-targets strong,
.shared-model-targets span {
  color: #d3b368;
}

.drag-overlay {
  background: rgba(67, 54, 155, 0.3);
}

.drag-overlay > div {
  border-color: var(--ui-accent);
  color: #d9d4ff;
  background: var(--ui-surface);
}

.dialog-backdrop {
  z-index: 80;
  background: rgba(5, 5, 7, 0.74);
  backdrop-filter: blur(2px);
}

.confirm-dialog {
  max-width: calc(100vw - 40px);
  max-height: calc(100vh - 40px);
  padding: 20px;
  border-color: var(--ui-border-strong);
  border-radius: 8px;
  color: var(--ui-text);
  background: var(--ui-surface);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
}

.confirm-dialog p,
.confirmation-details,
.enable-conflict-list ul {
  color: var(--ui-muted);
}

.confirm-dialog > strong,
.enable-conflict-list,
.enable-conflict-list details {
  border-color: var(--ui-border);
  background: #171719;
}

.duplicate-import-name-field,
.enable-conflict-list summary {
  color: var(--ui-text-soft);
}

.dialog-close-button {
  width: 30px;
  height: 30px;
  min-height: 30px;
  flex-basis: 30px;
  color: var(--ui-muted);
  font-size: 1rem;
}

.batch-archive-import {
  display: grid;
  gap: 10px;
  margin-top: 18px;
  padding: 14px;
  border: 1px solid #ded9cf;
  border-radius: 8px;
  background: #ffffff;
}

.batch-archive-import h3 {
  color: #292721;
}

.batch-archive-import .hint {
  color: #70695f;
}

.batch-archive-import-list,
.pending-import-list {
  display: grid;
  gap: 7px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.batch-archive-import-list li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 4px 10px;
  align-items: center;
  padding: 8px 10px;
  border: 1px solid #e3ded5;
  border-radius: 6px;
  background: #fbfaf7;
}

.batch-archive-name {
  min-width: 0;
  overflow: hidden;
  color: #34302a;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.batch-archive-import-list small {
  grid-column: 1 / -1;
  color: #746c62;
  overflow-wrap: anywhere;
}

.batch-archive-status {
  padding: 2px 7px;
  border: 1px solid #d5cec3;
  border-radius: 999px;
  color: #625b52;
  background: #f5f2ec;
  font-size: 0.72rem;
  white-space: nowrap;
}

.batch-archive-status.status-imported {
  border-color: #b8d8c9;
  color: #227354;
  background: #edf7f0;
}

.batch-archive-status.status-failed {
  border-color: #e8c0b8;
  color: #aa4639;
  background: #fdf0ed;
}

.batch-archive-status.status-needsRename,
.batch-archive-status.status-needsCandidate,
.batch-archive-status.status-needsConfirmation {
  border-color: #ead5aa;
  color: #8d621e;
  background: #fff8e8;
}

.pending-import-list {
  max-height: min(300px, 40vh);
  overflow: auto;
  padding: 2px;
}

.pending-import-list label {
  display: flex;
  gap: 9px;
  align-items: flex-start;
  padding: 8px 9px;
  border: 1px solid #e1dcd3;
  border-radius: 6px;
  color: #413c35;
  background: #fbfaf7;
}

.pending-import-list input {
  width: auto;
  min-height: auto;
  margin: 3px 0 0;
}

.pending-import-list span {
  min-width: 0;
  overflow-wrap: anywhere;
}

.remap-group-tabs button.active {
  border-color: rgba(136, 120, 242, 0.5);
  color: #dad5ff;
  background: var(--ui-accent-soft);
}

.remap-target-field {
  display: grid;
  gap: 6px;
}

.remap-target-label-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.remap-target-label-row label {
  color: var(--ui-muted);
  font-size: 0.78rem;
  font-weight: 700;
}

.remap-armor-controls {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.remap-fields label.remap-occupied-toggle,
.remap-target-label-row .remap-occupied-toggle {
  display: inline-flex;
  flex-direction: row;
  align-items: center;
  gap: 6px;
  color: var(--ui-muted);
  font-size: 0.76rem;
  font-weight: 560;
  white-space: nowrap;
  cursor: pointer;
  user-select: none;
}

.remap-fields label.remap-occupied-toggle input,
.remap-target-label-row .remap-occupied-toggle input {
  width: 14px;
  height: 14px;
  min-height: 0;
  flex: none;
  margin: 0;
  accent-color: var(--ui-accent);
  cursor: pointer;
}

.remap-rank-switch {
  display: inline-flex;
  gap: 4px;
  padding: 2px;
  border: 1px solid var(--ui-border);
  border-radius: 6px;
  background: var(--ui-surface-raised);
  width: fit-content;
}

.remap-rank-switch button {
  min-height: 24px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: 4px;
  color: var(--ui-muted);
  background: transparent;
  font-size: 0.74rem;
  font-weight: 620;
}

.remap-rank-switch button:hover:not(:disabled) {
  color: var(--ui-text);
  background: var(--ui-surface-hover);
  border-color: transparent;
}

.remap-rank-switch button.active {
  border-color: rgba(217, 119, 87, 0.45);
  color: #87452f;
  background: #f7e8df;
  font-weight: 700;
}

.preset-apply-dialog {
  width: min(560px, calc(100vw - 40px));
}

.preset-confirm-remap-toggle {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--ui-text-soft);
  font-size: 0.8rem;
  cursor: pointer;
}

.preset-confirm-remap-toggle input {
  width: 15px;
  height: 15px;
  min-height: 0;
  margin: 0;
  accent-color: var(--ui-accent);
}

.preset-plan-summary {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.preset-plan-summary span {
  padding: 4px 9px;
  border: 1px solid var(--ui-border);
  border-radius: 6px;
  color: var(--ui-text-soft);
  background: var(--ui-surface-raised);
  font-size: 0.78rem;
  font-weight: 600;
}

.preset-plan-list {
  padding: 8px 10px;
  border: 1px solid var(--ui-border);
  border-radius: 6px;
  background: var(--ui-surface-raised);
  font-size: 0.78rem;
}

.preset-plan-list summary {
  cursor: pointer;
  color: var(--ui-text);
  font-weight: 650;
}

.preset-plan-list ul {
  display: grid;
  gap: 4px;
  max-height: 160px;
  overflow-y: auto;
  margin: 8px 0 0;
  padding-left: 18px;
  color: var(--ui-muted);
}

@media (max-width: 760px) {
  .app-shell {
    height: auto;
    min-height: 100vh;
    grid-template-columns: 1fr;
    overflow: visible;
  }

  .app-workspace {
    height: auto;
    max-width: 100vw;
    min-height: 100vh;
    overflow: visible;
  }

  .workspace-content {
    padding: 16px 12px 40px;
    overflow: visible;
  }

  .remap-fields {
    grid-template-columns: 1fr;
  }

  .conflict-workspace {
    width: 100%;
    padding: 0;
  }

  .conflict-layout {
    grid-template-columns: 1fr;
  }

  .conflict-sidebar {
    border-right: 0;
    border-bottom: 1px solid var(--ui-border);
  }

  .conflict-order-list li {
    grid-template-columns: 34px minmax(0, 1fr);
  }

  .conflict-order-list .section-actions {
    grid-column: 1 / -1;
  }

  .panel-heading,
  .path-row,
  .notice,
  .file-preview li,
  .compact-list li,
  .mod-list > li {
    grid-template-columns: 1fr;
  }

  .panel-heading,
  .notice {
    display: grid;
  }

  .section-title-row {
    display: grid;
  }

  .section-actions {
    justify-content: flex-start;
  }

  .status-pill {
    width: fit-content;
  }

  .facts div {
    grid-template-columns: 1fr;
    gap: 4px;
  }

}
</style>

<style>
:root {
  font-family:
    Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI",
    sans-serif;
  font-size: 16px;
  line-height: 1.45;
  font-weight: 400;

  color: var(--ui-text);
  background: var(--ui-canvas);

  font-synthesis: none;
  text-rendering: optimizeLegibility;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
}

* {
  box-sizing: border-box;
}

body {
  min-width: 320px;
  min-height: 100vh;
  margin: 0;
  overflow: hidden;
}
</style>
