<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import type {
  ExecuteImportSessionRequest,
  ImportPlanFile,
  ImportSessionPlan,
  ImportSourceDecision,
  ImportUnitPlan,
  ModCategory,
  ModelReplacement,
} from "../api/modLibrary";
import { localizeGameText, type GameTextLanguage } from "../domain/gameText";
import { l, localizeBackendText, localizeCategoryName, localizeDomainTerm } from "../i18n";
import UiIcon from "./UiIcon.vue";

interface DraftUnit {
  unitId: string;
  relativeLabel: string;
  deployRoot: string;
  requiresGameRootConfirmation: boolean;
  originalSuggestedName: string;
  nameConflictWith: string | null;
  suggestedUniqueName: string;
  duplicateContentModName: string | null;
  recognizedTargets: ModelReplacement[];
  suggestedNewCategoryNames: string[];
  warnings: string[];
  files: ImportPlanFile[];
  enabled: boolean;
  name: string;
  note: string;
  categoryIds: string[];
  useAutoCategories: boolean;
  allowGameRoot: boolean;
  selectedSourcePaths: string[];
  showStandardFiles: boolean;
  showTagPicker: boolean;
}

interface DraftSource {
  sourceId: string;
  originalPath: string;
  displayName: string;
  sourceKind: string;
  packageKind: string;
  warnings: string[];
  error: string | null;
  enabled: boolean;
  asBranchGroup: boolean;
  groupName: string;
  units: DraftUnit[];
}

const props = defineProps<{
  open: boolean;
  plan: ImportSessionPlan | null;
  isAnalyzing: boolean;
  isExecuting: boolean;
  error: string;
  categories: ModCategory[];
  existingModNames: string[];
  gameTextLanguage: GameTextLanguage;
}>();

const emit = defineEmits<{
  close: [];
  pickArchives: [];
  pickFolder: [];
  createCategory: [name: string, targetUnitId: string];
  confirm: [request: ExecuteImportSessionRequest];
}>();

const draftSources = ref<DraftSource[]>([]);
const activeSourceId = ref("");
const newCategoryInputs = reactive<Record<string, string>>({});
const newCategoryTargetUnitId = ref<string | null>(null);

watch(
  () => props.plan,
  (nextPlan) => {
    if (!nextPlan) {
      draftSources.value = [];
      activeSourceId.value = "";
      return;
    }
    draftSources.value = nextPlan.items.map((item) => ({
      sourceId: item.sourceId,
      originalPath: item.originalPath,
      displayName: item.displayName,
      sourceKind: item.sourceKind,
      packageKind: item.packageKind,
      warnings: item.warnings,
      error: item.error,
      enabled: !item.error && item.units.length > 0,
      asBranchGroup: item.suggestedAsBranchGroup,
      groupName: item.suggestedGroupName || item.displayName,
      units: item.units.map((unit) => createDraftUnit(unit)),
    }));
    activeSourceId.value = draftSources.value[0]?.sourceId ?? "";
  },
  { immediate: true },
);

// 新建标签后自动选中到发起新建的单元上，提升导入中打标签流畅度。
watch(
  () => props.categories.length,
  (nextLen, prevLen) => {
    if (nextLen <= prevLen || !newCategoryTargetUnitId.value) return;
    const latest = props.categories[props.categories.length - 1];
    if (!latest) return;
    const targetId = newCategoryTargetUnitId.value;
    newCategoryTargetUnitId.value = null;
    for (const source of draftSources.value) {
      const unit = source.units.find((u) => u.unitId === targetId);
      if (unit && !unit.categoryIds.includes(latest.id)) {
        unit.categoryIds.push(latest.id);
      }
    }
  },
);

function createDraftUnit(unit: ImportUnitPlan): DraftUnit {
  return {
    unitId: unit.unitId,
    relativeLabel: unit.relativeLabel,
    deployRoot: unit.deployRoot,
    requiresGameRootConfirmation: unit.requiresGameRootConfirmation,
    originalSuggestedName: unit.suggestedName,
    nameConflictWith: unit.nameConflictWith,
    suggestedUniqueName: unit.suggestedUniqueName,
    duplicateContentModName: unit.duplicateContentModName,
    recognizedTargets: unit.recognizedTargets,
    suggestedNewCategoryNames: unit.suggestedNewCategoryNames,
    warnings: unit.warnings,
    files: unit.files,
    enabled: true,
    name: unit.suggestedName,
    note: "",
    categoryIds: [...unit.suggestedCategoryIds],
    useAutoCategories: true,
    allowGameRoot: !unit.requiresGameRootConfirmation,
    selectedSourcePaths: unit.files.filter((f) => f.defaultSelected).map((f) => f.sourcePath),
    showStandardFiles: false,
    showTagPicker: false,
  };
}

const activeSource = computed<DraftSource | null>(() => {
  return draftSources.value.find((s) => s.sourceId === activeSourceId.value) ?? draftSources.value[0] ?? null;
});

const existingNameSet = computed(() => {
  return new Set(props.existingModNames.map((n) => n.trim().toLowerCase()));
});

const categoryDisplayOptions = computed(() => {
  const byId = new Map(props.categories.map((cat) => [cat.id, cat]));
  return props.categories.map((cat) => {
    const parent = cat.parentId ? byId.get(cat.parentId) : null;
    return {
      id: cat.id,
      label: parent
        ? `${localizeCategoryName(parent.name)} / ${localizeCategoryName(cat.name)}`
        : localizeCategoryName(cat.name),
    };
  });
});

/** 统计当前会话内已启用单元的名称频次，及时标出同批次撞名。 */
const batchEnabledNameCounts = computed(() => {
  const counts = new Map<string, number>();
  for (const source of draftSources.value) {
    if (!source.enabled) continue;
    for (const unit of source.units) {
      if (!unit.enabled) continue;
      const key = unit.name.trim().toLowerCase();
      if (!key) continue;
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  return counts;
});

function unitSelectedFiles(unit: DraftUnit): ImportPlanFile[] {
  const selected = new Set(unit.selectedSourcePaths);
  return unit.files.filter((f) => selected.has(f.sourcePath));
}

function unitStandardFiles(unit: DraftUnit): ImportPlanFile[] {
  return unit.files.filter((f) => f.category === "nativePc" || f.category === "splCSharp");
}

function unitSpecialFiles(unit: DraftUnit): ImportPlanFile[] {
  return unit.files.filter((f) => f.category !== "nativePc" && f.category !== "splCSharp");
}

function unitHasSelectedGameRootFile(unit: DraftUnit): boolean {
  return unitSelectedFiles(unit).some(
    (f) => !f.deployRelativePath.replace(/\\/g, "/").toLowerCase().startsWith("nativepc/"),
  );
}

function unitValidationError(unit: DraftUnit): string | null {
  if (!unit.enabled) return null;
  const trimmed = unit.name.trim();
  if (!trimmed) return l("请填写 MOD 名称。", "Please enter a MOD name.");
  const key = trimmed.toLowerCase();
  if (existingNameSet.value.has(key)) {
    return l(
      `与 MOD 库中已有项目「${trimmed}」重名，请修改名称。`,
      `Name "${trimmed}" already exists in the library. Please rename it.`,
    );
  }
  if ((batchEnabledNameCounts.value.get(key) ?? 0) > 1) {
    return l(
      `本次导入队列中存在重复名称「${trimmed}」，请区分名称。`,
      `Duplicate name "${trimmed}" in this import queue. Please use distinct names.`,
    );
  }
  if (unit.selectedSourcePaths.length === 0) {
    return l("请至少勾选一个要导入的文件。", "Please select at least one file to import.");
  }
  if (unit.requiresGameRootConfirmation && unitHasSelectedGameRootFile(unit) && !unit.allowGameRoot) {
    return l(
      "包含游戏根目录文件，请先勾选下方的根目录部署确认。",
      "Contains game-root files. Please check the game-root confirmation box below.",
    );
  }
  return null;
}

function sourceValidationError(source: DraftSource): string | null {
  if (!source.enabled) return null;
  if (source.error) return localizeBackendText(source.error);
  const enabledUnits = source.units.filter((u) => u.enabled);
  if (!enabledUnits.length) {
    return l(
      "至少勾选一个要导入的分支，或取消勾选整个来源。",
      "Select at least one variant, or uncheck this source.",
    );
  }
  for (const unit of enabledUnits) {
    const err = unitValidationError(unit);
    if (err) return err;
  }
  if (source.asBranchGroup && enabledUnits.length >= 2 && !source.groupName.trim()) {
    return l("请填写分支组名称。", "Please enter a branch group name.");
  }
  return null;
}

function sourceStatusBadge(source: DraftSource): { label: string; tone: "ok" | "warn" | "error" | "muted" } {
  if (source.error) return { label: l("解析失败", "Error"), tone: "error" };
  if (!source.enabled) return { label: l("已跳过", "Skipped"), tone: "muted" };
  if (sourceValidationError(source)) return { label: l("需处理", "Action Needed"), tone: "warn" };
  if (source.units.length > 1) return { label: l(`${source.units.length} 分支`, `${source.units.length} Variants`), tone: "warn" };
  const unit = source.units[0];
  if (unit && unitSpecialFiles(unit).length > 0) {
    return { label: l("含额外文件", "Extra Files"), tone: "warn" };
  }
  return { label: l("就绪", "Ready"), tone: "ok" };
}

const summaryStats = computed(() => {
  let modCount = 0;
  let selectedFileCount = 0;
  let skippedFileCount = 0;
  let issueCount = 0;

  for (const source of draftSources.value) {
    if (!source.enabled) continue;
    if (sourceValidationError(source)) issueCount += 1;
    for (const unit of source.units) {
      if (!unit.enabled) continue;
      modCount += 1;
      const selected = unit.selectedSourcePaths.length;
      selectedFileCount += selected;
      skippedFileCount += Math.max(0, unit.files.length - selected);
    }
  }
  return { modCount, selectedFileCount, skippedFileCount, issueCount };
});

const canConfirmImport = computed(() => {
  return (
    Boolean(props.plan) &&
    !props.isAnalyzing &&
    !props.isExecuting &&
    summaryStats.value.modCount > 0 &&
    summaryStats.value.issueCount === 0
  );
});

function fileCategoryLabel(category: string): string {
  switch (category) {
    case "gameRootLoader":
      return l("加载器 / 根目录", "Loader / Game Root");
    case "unknownExtra":
      return l("外层文件", "Outer File");
    case "nonGameExtra":
      return l("非游戏杂项", "Non-Game Extra");
    case "splCSharp":
      return l("SPL (C#) 插件", "SPL (C#) Plugin");
    default:
      return "nativePC";
  }
}

function deployRootLabel(unit: DraftUnit): string {
  const selected = unitSelectedFiles(unit);
  const hasNative = selected.some((f) =>
    f.deployRelativePath.replace(/\\/g, "/").toLowerCase().startsWith("nativepc/"),
  );
  const hasRoot = selected.some(
    (f) => !f.deployRelativePath.replace(/\\/g, "/").toLowerCase().startsWith("nativepc/"),
  );
  if (hasNative && hasRoot) return l("nativePC + 游戏根目录", "nativePC + Game Root");
  if (hasRoot) return l("游戏根目录", "Game Root");
  return "nativePC";
}

function formatTargetPill(target: ModelReplacement): string {
  const name = target.displayNames[0] || target.modelId;
  const localized = localizeGameText(name, props.gameTextLanguage);
  const sub = localizeDomainTerm(target.subKind);
  if (sub && sub !== localized) {
    return `${sub} · ${localized}`;
  }
  return localized;
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function selectRecommendedFiles(unit: DraftUnit) {
  unit.selectedSourcePaths = unit.files.filter((f) => f.defaultSelected).map((f) => f.sourcePath);
}

function selectAllFiles(unit: DraftUnit) {
  unit.selectedSourcePaths = unit.files.map((f) => f.sourcePath);
}

function selectOnlyStandardFiles(unit: DraftUnit) {
  unit.selectedSourcePaths = unitStandardFiles(unit).map((f) => f.sourcePath);
}

function toggleCategoryOnUnit(unit: DraftUnit, categoryId: string) {
  const index = unit.categoryIds.indexOf(categoryId);
  if (index >= 0) {
    unit.categoryIds.splice(index, 1);
  } else {
    unit.categoryIds.push(categoryId);
  }
}

function submitNewCategory(unit: DraftUnit) {
  const name = (newCategoryInputs[unit.unitId] || "").trim();
  if (!name) return;
  newCategoryTargetUnitId.value = unit.unitId;
  newCategoryInputs[unit.unitId] = "";
  emit("createCategory", name, unit.unitId);
}

function applySuggestedUniqueName(unit: DraftUnit) {
  unit.name = unit.suggestedUniqueName;
}

function toggleAllUnits(source: DraftSource, checked: boolean) {
  for (const unit of source.units) {
    unit.enabled = checked;
  }
}

function handleConfirm() {
  if (!props.plan || !canConfirmImport.value) return;
  const sources: ImportSourceDecision[] = [];
  for (const source of draftSources.value) {
    if (!source.enabled) continue;
    const enabledUnits = source.units.filter((u) => u.enabled);
    if (!enabledUnits.length) continue;
    sources.push({
      sourceId: source.sourceId,
      originalPath: source.originalPath,
      asBranchGroup: source.asBranchGroup && enabledUnits.length >= 2,
      groupName: source.asBranchGroup && enabledUnits.length >= 2 ? source.groupName.trim() : null,
      units: enabledUnits.map((unit) => {
        const selectedFiles = unitSelectedFiles(unit);
        const hasGameRoot = selectedFiles.some(
          (f) => !f.deployRelativePath.replace(/\\/g, "/").toLowerCase().startsWith("nativepc/"),
        );
        return {
          unitId: unit.unitId,
          name: unit.name.trim(),
          note: unit.note.trim(),
          categoryIds: [...unit.categoryIds],
          useAutoCategories: unit.useAutoCategories,
          // 仅当不需要根目录安全门禁或用户已显式勾选允许时才放行根目录文件
          allowGameRoot: !hasGameRoot || !unit.requiresGameRootConfirmation || unit.allowGameRoot,
          files: selectedFiles.map((f) => ({
            sourcePath: f.sourcePath,
            sourceRelativePath: f.sourceRelativePath,
            deployRelativePath: f.deployRelativePath,
          })),
        };
      }),
    });
  }
  emit("confirm", {
    sessionId: props.plan.sessionId,
    sources,
  });
}
</script>

<template>
  <div
    v-if="open"
    class="import-modal-backdrop"
    role="presentation"
    @click.self="!isAnalyzing && !isExecuting && $emit('close')"
  >
    <section
      class="import-modal"
      :class="{ 'has-queue': draftSources.length > 1 }"
      role="dialog"
      aria-modal="true"
      aria-labelledby="import-modal-title"
    >
      <header class="import-modal-header">
        <div>
          <h2 id="import-modal-title">{{ l("导入 MOD", "Import MOD") }}</h2>
          <p class="import-modal-subtitle">
            <template v-if="isAnalyzing">{{ l("正在解包并分析 MOD 结构与文件分类…", "Extracting and analyzing MOD structure & files...") }}</template>
            <template v-else-if="plan">
              {{ l("确认名称、标签与要导入的文件；导入仅复制到本地 MOD 库，不会立即修改游戏目录。", "Review name, tags, and files to import. Files are copied to your local library without modifying the game folder.") }}
            </template>
            <template v-else>
              {{ l("可直接拖动压缩包（.zip / .7z / .rar）或文件夹到窗口任意位置，或在下方手动选择。", "Drop archives (.zip / .7z / .rar) or folders anywhere on the window, or pick them below.") }}
            </template>
          </p>
        </div>
        <button
          type="button"
          class="import-close-btn"
          :aria-label="l('关闭', 'Close')"
          :disabled="isAnalyzing || isExecuting"
          @click="$emit('close')"
        >
          <span aria-hidden="true">&times;</span>
        </button>
      </header>

      <p v-if="error" class="import-modal-error">{{ localizeBackendText(error) }}</p>

      <!-- 状态 1：未选择来源时的空态选择区 -->
      <div v-if="!plan && !isAnalyzing" class="import-empty-dropzone">
        <div class="import-empty-icon"><UiIcon name="plus" /></div>
        <h3>{{ l("拖入 MOD 压缩包或文件夹", "Drop MOD Archives or Folders") }}</h3>
        <p>{{ l("支持单个或批量拖入 .zip / .7z / .rar 压缩包与本地文件夹，支持自动识别 nativePC、SPL、AsteraLoader 与多分支包。", "Drop one or more .zip / .7z / .rar archives or folders. Automatically detects nativePC, SPL, AsteraLoader, and multi-variant packs.") }}</p>
        <div class="import-empty-actions">
          <button type="button" class="import-primary-btn" @click="$emit('pickArchives')">
            {{ l("选择压缩包（可多选）", "Select Archives") }}
          </button>
          <button type="button" class="import-secondary-btn" @click="$emit('pickFolder')">
            {{ l("选择文件夹", "Select Folder") }}
          </button>
        </div>
      </div>

      <!-- 状态 2：正在解包与分析 -->
      <div v-else-if="isAnalyzing" class="import-analyzing-state">
        <div class="import-spinner" aria-hidden="true" />
        <p>{{ l("正在解包并扫描目录结构、模型替换与附带文件，请稍候…", "Extracting and scanning structure, model targets, and extra files...") }}</p>
      </div>

      <!-- 状态 3：统一确认与编辑界面 -->
      <div v-else-if="plan" class="import-modal-body">
        <!-- 多包时左侧队列栏 -->
        <aside v-if="draftSources.length > 1" class="import-queue-sidebar">
          <div class="import-queue-header">
            <span>{{ l(`导入队列（${draftSources.filter((s) => s.enabled).length} / ${draftSources.length}）`, `Import Queue (${draftSources.filter((s) => s.enabled).length} / ${draftSources.length})`) }}</span>
          </div>
          <ul class="import-queue-list">
            <li
              v-for="source in draftSources"
              :key="source.sourceId"
              :class="{ active: activeSource?.sourceId === source.sourceId, disabled: !source.enabled }"
              @click="activeSourceId = source.sourceId"
            >
              <input
                v-model="source.enabled"
                type="checkbox"
                :disabled="Boolean(source.error)"
                @click.stop
              />
              <div class="import-queue-item-copy">
                <strong :title="source.displayName">{{ source.displayName }}</strong>
                <span class="import-badge" :class="`tone-${sourceStatusBadge(source).tone}`">
                  {{ sourceStatusBadge(source).label }}
                </span>
              </div>
            </li>
          </ul>
        </aside>

        <!-- 主确认编辑区 -->
        <div v-if="activeSource" class="import-detail-pane">
          <div v-if="activeSource.error" class="import-alert tone-error">
            <strong>{{ l(`${activeSource.displayName} 解析失败`, `Failed to analyze ${activeSource.displayName}`) }}</strong>
            <p>{{ localizeBackendText(activeSource.error) }}</p>
          </div>

          <template v-else>
            <!-- 多分支 / 合集顶部控制栏 -->
            <div v-if="activeSource.units.length > 1" class="import-branch-bar">
              <div class="import-branch-bar-top">
                <div>
                  <strong>
                    {{
                      activeSource.packageKind === "collection"
                        ? l(`检测到 ${activeSource.units.length} 个子包 / MOD`, `Detected ${activeSource.units.length} sub-packages / MODs`)
                        : l(`检测到 ${activeSource.units.length} 个可选分支`, `Detected ${activeSource.units.length} optional variants`)
                    }}
                  </strong>
                  <span class="import-muted">
                    {{
                      activeSource.asBranchGroup
                        ? l("已勾选的分支将合并为互斥分支组，便于一键切换。", "Selected variants will be grouped together for one-click switching.")
                        : l("已勾选的项目将分别作为独立 MOD 导入。", "Selected items will be imported as independent MODs.")
                    }}
                  </span>
                </div>
                <div class="import-inline-links">
                  <button type="button" class="import-link-btn" @click="toggleAllUnits(activeSource, true)">
                    {{ l("全选", "Select All") }}
                  </button>
                  <button type="button" class="import-link-btn" @click="toggleAllUnits(activeSource, false)">
                    {{ l("全不选", "Deselect All") }}
                  </button>
                </div>
              </div>
              <div class="import-branch-controls">
                <label class="import-radio-label">
                  <input v-model="activeSource.asBranchGroup" type="radio" :value="true" />
                  <span>{{ l("作为分支组导入", "Import as Branch Group") }}</span>
                </label>
                <label class="import-radio-label">
                  <input v-model="activeSource.asBranchGroup" type="radio" :value="false" />
                  <span>{{ l("作为独立 MOD 导入", "Import as Standalone MODs") }}</span>
                </label>
                <label
                  v-if="activeSource.asBranchGroup && activeSource.units.filter((u) => u.enabled).length >= 2"
                  class="import-group-name-input"
                >
                  <span>{{ l("分支组名称", "Group Name") }}</span>
                  <input v-model="activeSource.groupName" type="text" maxlength="120" />
                </label>
              </div>
            </div>

            <!-- 逐个 MOD 单元卡片 -->
            <div
              v-for="unit in activeSource.units"
              :key="unit.unitId"
              class="import-unit-card"
              :class="{ 'is-disabled': !unit.enabled }"
            >
              <div class="import-unit-top-row">
                <label v-if="activeSource.units.length > 1" class="import-unit-enable-check">
                  <input v-model="unit.enabled" type="checkbox" />
                  <span class="import-unit-rel">{{ unit.relativeLabel || unit.originalSuggestedName }}</span>
                </label>
                <div class="import-unit-pills">
                  <span class="import-pill">{{ deployRootLabel(unit) }}</span>
                  <span class="import-pill">{{ l(`已选 ${unit.selectedSourcePaths.length} / ${unit.files.length} 文件`, `${unit.selectedSourcePaths.length} / ${unit.files.length} files selected`) }}</span>
                  <span
                    v-for="target in unit.recognizedTargets.slice(0, 4)"
                    :key="`${target.modelKind}-${target.modelId}`"
                    class="import-pill pill-target"
                  >
                    {{ formatTargetPill(target) }}
                  </span>
                </div>
              </div>

              <template v-if="unit.enabled">
                <!-- 名称与备注 -->
                <div class="import-fields-grid">
                  <label class="import-field">
                    <span>{{ l("MOD 名称", "MOD Name") }}</span>
                    <div class="import-name-row">
                      <input
                        v-model="unit.name"
                        type="text"
                        maxlength="120"
                        :placeholder="l('输入 MOD 显示名称', 'Enter display name')"
                      />
                      <button
                        v-if="
                          existingNameSet.has(unit.name.trim().toLowerCase()) ||
                          (batchEnabledNameCounts.get(unit.name.trim().toLowerCase()) ?? 0) > 1
                        "
                        type="button"
                        class="import-secondary-btn compact"
                        @click="applySuggestedUniqueName(unit)"
                      >
                        {{ l("自动改名", "Auto Rename") }}
                      </button>
                    </div>
                  </label>
                  <label class="import-field">
                    <span>{{ l("备注（可选）", "Note (Optional)") }}</span>
                    <input
                      v-model="unit.note"
                      type="text"
                      maxlength="240"
                      :placeholder="l('例如：来源作者、前置要求或搭配说明', 'e.g. author, prerequisites, or notes')"
                    />
                  </label>
                </div>

                <!-- 校验提示 / 重复内容提示 -->
                <p v-if="unitValidationError(unit)" class="import-inline-alert tone-error">
                  {{ unitValidationError(unit) }}
                </p>
                <p v-if="unit.duplicateContentModName" class="import-inline-alert tone-warn">
                  {{ l(`MOD 库中已有文件完全一致的项目「${unit.duplicateContentModName}」，可确认是否需要重复导入。`, `Identical files already exist in "${unit.duplicateContentModName}". Verify whether you want a duplicate copy.`) }}
                </p>

                <!-- 标签（分类）选择区 -->
                <div class="import-tags-block">
                  <div class="import-tags-header">
                    <span>{{ l("标签 / 分类", "Tags / Categories") }}</span>
                    <label class="import-auto-tag-toggle">
                      <input v-model="unit.useAutoCategories" type="checkbox" />
                      <span>{{ l("保留自动识别标签", "Keep auto-detected tags") }}</span>
                    </label>
                    <span
                      v-if="unit.useAutoCategories && unit.suggestedNewCategoryNames.length"
                      class="import-auto-tag-hint"
                    >
                      {{ l("将自动归入：", "Auto-assign: ") }}{{ unit.suggestedNewCategoryNames.map(localizeCategoryName).join(l("、", ", ")) }}
                    </span>
                  </div>
                  <div class="import-tag-chips">
                    <button
                      v-for="cat in categoryDisplayOptions"
                      :key="cat.id"
                      type="button"
                      class="import-tag-chip"
                      :class="{ selected: unit.categoryIds.includes(cat.id) }"
                      @click="toggleCategoryOnUnit(unit, cat.id)"
                    >
                      {{ cat.label }}
                    </button>
                    <form class="import-new-tag-form" @submit.prevent="submitNewCategory(unit)">
                      <input
                        v-model="newCategoryInputs[unit.unitId]"
                        type="text"
                        maxlength="40"
                        :placeholder="l('+ 新建标签', '+ New tag')"
                      />
                      <button
                        v-if="(newCategoryInputs[unit.unitId] || '').trim()"
                        type="submit"
                        class="import-link-btn"
                      >
                        {{ l("添加", "Add") }}
                      </button>
                    </form>
                  </div>
                </div>

                <!-- 纯游戏根目录包安全确认 -->
                <label
                  v-if="unit.requiresGameRootConfirmation && unitHasSelectedGameRootFile(unit)"
                  class="import-gameroot-guard"
                >
                  <input v-model="unit.allowGameRoot" type="checkbox" />
                  <span>
                    <strong>{{ l("确认按游戏根目录部署", "Confirm Game-Root Deployment") }}</strong>{{ l("：此包未包含标准 nativePC 目录，启用后所选文件将直接复制到 MHW 游戏根目录。", ": No standard nativePC folder found. Selected files will be copied directly to the MHW game root when enabled.") }}
                  </span>
                </label>

                <!-- 额外 / 加载器 / 非游戏杂项文件（默认展开、绝不静默省略） -->
                <div v-if="unitSpecialFiles(unit).length" class="import-files-box special">
                  <div class="import-files-box-header">
                    <div>
                      <strong>
                        {{ l("附带 / 外层文件确认（已选 ", "Extra / Outer Files (") }}{{
                          unitSpecialFiles(unit).filter((f) =>
                            unit.selectedSourcePaths.includes(f.sourcePath),
                          ).length
                        }}
                        / {{ unitSpecialFiles(unit).length }}{{ l("）", " selected)") }}
                      </strong>
                      <span class="import-muted">
                        {{ l("加载器根目录文件默认勾选；说明文档、预览图与杂项默认不勾，可按需自由勾选。", "Loader game-root files are checked by default; docs, preview images, and junk are unchecked by default.") }}
                      </span>
                    </div>
                    <div class="import-inline-links">
                      <button type="button" class="import-link-btn" @click="selectRecommendedFiles(unit)">
                        {{ l("仅选推荐", "Recommended") }}
                      </button>
                      <button type="button" class="import-link-btn" @click="selectAllFiles(unit)">
                        {{ l("全选全部", "Select All") }}
                      </button>
                      <button
                        v-if="unitStandardFiles(unit).length"
                        type="button"
                        class="import-link-btn"
                        @click="selectOnlyStandardFiles(unit)"
                      >
                        {{ l("仅留标准文件", "Standard Only") }}
                      </button>
                    </div>
                  </div>
                  <ul class="import-file-check-list">
                    <li v-for="file in unitSpecialFiles(unit)" :key="file.sourcePath">
                      <label class="import-file-row">
                        <input
                          v-model="unit.selectedSourcePaths"
                          type="checkbox"
                          :value="file.sourcePath"
                        />
                        <span class="import-file-info">
                          <span class="import-file-title-line">
                            <strong>{{ file.sourceRelativePath }}</strong>
                            <span class="import-cat-badge" :class="`cat-${file.category}`">
                              {{ fileCategoryLabel(file.category) }}
                            </span>
                            <small class="import-file-size">{{ formatFileSize(file.sizeBytes) }}</small>
                          </span>
                          <small class="import-file-target">{{ l("目标：", "Target: ") }}{{ file.deployRelativePath }}</small>
                          <small class="import-file-reason">{{ localizeBackendText(file.reason) }}</small>
                        </span>
                      </label>
                    </li>
                  </ul>
                </div>

                <!-- 标准 nativePC / SPL C# 文件清单（可展开逐个勾选） -->
                <div v-if="unitStandardFiles(unit).length" class="import-files-box">
                  <button
                    type="button"
                    class="import-files-toggle"
                    @click="unit.showStandardFiles = !unit.showStandardFiles"
                  >
                    <span>
                      {{ unit.showStandardFiles ? "▾" : "▸" }}
                      {{ l("标准 MOD 文件（已选 ", "Standard MOD Files (") }}{{
                        unitStandardFiles(unit).filter((f) =>
                          unit.selectedSourcePaths.includes(f.sourcePath),
                        ).length
                      }}
                      / {{ unitStandardFiles(unit).length }}{{ l(" 个）", ")") }}
                    </span>
                    <small class="import-muted">{{ unit.showStandardFiles ? l("点击收起", "Click to collapse") : l("点击展开查看或增删", "Click to inspect or toggle") }}</small>
                  </button>
                  <ul v-if="unit.showStandardFiles" class="import-file-check-list compact">
                    <li v-for="file in unitStandardFiles(unit)" :key="file.sourcePath">
                      <label class="import-file-row compact">
                        <input
                          v-model="unit.selectedSourcePaths"
                          type="checkbox"
                          :value="file.sourcePath"
                        />
                        <span class="import-file-info">
                          <span class="import-file-title-line">
                            <strong>{{ file.deployRelativePath }}</strong>
                            <small class="import-file-size">{{ formatFileSize(file.sizeBytes) }}</small>
                          </span>
                        </span>
                      </label>
                    </li>
                  </ul>
                </div>

                <!-- 单元级警告 -->
                <ul v-if="unit.warnings.length" class="import-warning-list">
                  <li v-for="w in unit.warnings" :key="w">{{ localizeBackendText(w) }}</li>
                </ul>
              </template>
            </div>
          </template>
        </div>
      </div>

      <footer class="import-modal-footer">
        <div class="import-footer-summary">
          <template v-if="plan && !isAnalyzing">
            {{ l("将导入 ", "Importing ") }}<strong>{{ summaryStats.modCount }}</strong>{{ l(" 个 MOD（共 ", " MOD(s) (") }}
            <strong>{{ summaryStats.selectedFileCount }}</strong>{{ l(" 个文件", " files") }}<template
              v-if="summaryStats.skippedFileCount > 0"
            >{{ l(`，未导入 ${summaryStats.skippedFileCount} 个附带/取消勾选文件`, `, ${summaryStats.skippedFileCount} unchecked/extra skipped`) }}</template>{{ l("）", ")") }}
            <span v-if="summaryStats.issueCount > 0" class="import-footer-issue">
              · {{ l(`还有 ${summaryStats.issueCount} 项待处理`, `${summaryStats.issueCount} issue(s) to resolve`) }}
            </span>
          </template>
          <template v-else-if="!isAnalyzing">
            {{ l("提示：也可随时直接将压缩包或文件夹拖入 Acumod 主窗口。", "Tip: You can drop archives or folders anywhere onto the main window anytime.") }}
          </template>
        </div>
        <div class="import-footer-actions">
          <button
            v-if="plan && !isAnalyzing"
            type="button"
            class="import-secondary-btn"
            :disabled="isExecuting"
            @click="$emit('pickArchives')"
          >
            {{ l("重新选择", "Pick Again") }}
          </button>
          <button
            type="button"
            class="import-secondary-btn"
            :disabled="isAnalyzing || isExecuting"
            @click="$emit('close')"
          >
            {{ l("取消", "Cancel") }}
          </button>
          <button
            v-if="plan"
            type="button"
            class="import-primary-btn"
            :disabled="!canConfirmImport"
            @click="handleConfirm"
          >
            {{ isExecuting ? l("导入中…", "Importing...") : l("确认导入到 MOD 库", "Confirm Import") }}
          </button>
        </div>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.import-modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 65;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgba(31, 27, 23, 0.42);
  backdrop-filter: blur(2px);
}

.import-modal {
  display: flex;
  flex-direction: column;
  width: min(820px, 100%);
  max-height: min(86vh, 840px);
  border: 1px solid var(--ui-border-strong, #d8d0c4);
  border-radius: 12px;
  background: var(--ui-canvas, #f7f4ee);
  color: var(--ui-text, #26221e);
  box-shadow: 0 22px 54px rgba(28, 22, 16, 0.22);
  overflow: hidden;
}

.import-modal.has-queue {
  width: min(1020px, 100%);
}

.import-modal-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 14px;
  padding: 16px 20px 14px;
  border-bottom: 1px solid var(--ui-border, #e5dfd5);
  background: var(--ui-surface, #ffffff);
}

.import-modal-header h2 {
  margin: 0;
  font-size: 1.08rem;
  font-weight: 700;
  color: var(--ui-text, #26221e);
}

.import-modal-subtitle {
  margin: 4px 0 0;
  font-size: 0.82rem;
  color: var(--ui-muted, #6f675e);
}

.import-close-btn {
  display: grid;
  width: 30px;
  height: 30px;
  min-height: 30px;
  padding: 0;
  place-items: center;
  border: 1px solid var(--ui-border-strong, #d8d0c4);
  border-radius: 7px;
  background: var(--ui-surface, #ffffff);
  color: var(--ui-muted, #6f675e);
  font-size: 1.1rem;
  cursor: pointer;
}

.import-modal-error {
  margin: 12px 20px 0;
  padding: 9px 12px;
  border: 1px solid #e7bbb2;
  border-radius: 8px;
  background: #fdf1ee;
  color: #a63d30;
  font-size: 0.83rem;
}

.import-empty-dropzone {
  display: grid;
  place-items: center;
  text-align: center;
  gap: 10px;
  margin: 20px;
  padding: 40px 24px;
  border: 1.5px dashed #cfc5b7;
  border-radius: 10px;
  background: var(--ui-surface, #ffffff);
}

.import-empty-icon {
  display: grid;
  width: 44px;
  height: 44px;
  place-items: center;
  border-radius: 10px;
  background: #f5ebe3;
  color: #c96442;
}

.import-empty-dropzone h3 {
  margin: 0;
  font-size: 1rem;
  color: var(--ui-text, #26221e);
}

.import-empty-dropzone p {
  margin: 0;
  max-width: 460px;
  font-size: 0.83rem;
  color: var(--ui-muted, #6f675e);
  line-height: 1.5;
}

.import-empty-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 6px;
}

.import-analyzing-state {
  display: grid;
  place-items: center;
  gap: 12px;
  padding: 56px 24px;
  color: var(--ui-muted, #6f675e);
  font-size: 0.88rem;
}

.import-spinner {
  width: 28px;
  height: 28px;
  border: 3px solid #e5ddd2;
  border-top-color: #c96442;
  border-radius: 50%;
  animation: import-spin 0.8s linear infinite;
}

@keyframes import-spin {
  to {
    transform: rotate(360deg);
  }
}

.import-modal-body {
  display: flex;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
}

.import-queue-sidebar {
  display: flex;
  flex-direction: column;
  width: 250px;
  flex-shrink: 0;
  border-right: 1px solid var(--ui-border, #e5dfd5);
  background: #f2eee6;
  overflow: hidden;
}

.import-queue-header {
  padding: 10px 12px;
  border-bottom: 1px solid var(--ui-border, #e5dfd5);
  font-size: 0.78rem;
  font-weight: 600;
  color: var(--ui-muted, #6f675e);
}

.import-queue-list {
  flex: 1 1 auto;
  margin: 0;
  padding: 8px;
  list-style: none;
  overflow: auto;
  display: grid;
  align-content: start;
  gap: 6px;
}

.import-queue-list li {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr);
  align-items: start;
  gap: 8px;
  padding: 8px 9px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  cursor: pointer;
}

.import-queue-list li:hover {
  background: #ebe5da;
}

.import-queue-list li.active {
  border-color: #d6c8b6;
  background: #ffffff;
}

.import-queue-list li.disabled {
  opacity: 0.58;
}

.import-queue-item-copy {
  display: grid;
  gap: 4px;
  min-width: 0;
}

.import-queue-item-copy strong {
  font-size: 0.82rem;
  color: var(--ui-text, #26221e);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.import-badge {
  justify-self: start;
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 0.7rem;
  border: 1px solid #d5cdc0;
  background: #f5f2ec;
  color: #625a50;
}

.import-badge.tone-ok {
  border-color: #b8d8c9;
  background: #edf7f0;
  color: #227354;
}

.import-badge.tone-warn {
  border-color: #ead5aa;
  background: #fff8e8;
  color: #8d621e;
}

.import-badge.tone-error {
  border-color: #e8c0b8;
  background: #fdf0ed;
  color: #aa4639;
}

.import-detail-pane {
  flex: 1 1 auto;
  min-width: 0;
  padding: 16px 20px;
  overflow: auto;
  display: grid;
  align-content: start;
  gap: 14px;
}

.import-branch-bar {
  display: grid;
  gap: 10px;
  padding: 12px 14px;
  border: 1px solid var(--ui-border, #e5dfd5);
  border-radius: 9px;
  background: var(--ui-surface, #ffffff);
}

.import-branch-bar-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.import-branch-bar-top strong {
  display: block;
  font-size: 0.9rem;
}

.import-branch-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 14px;
}

.import-radio-label {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 0.83rem;
  color: var(--ui-text, #26221e);
  cursor: pointer;
}

.import-group-name-input {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex: 1 1 220px;
  font-size: 0.8rem;
  color: var(--ui-muted, #6f675e);
}

.import-group-name-input input {
  flex: 1 1 auto;
  min-width: 140px;
}

.import-unit-card {
  display: grid;
  gap: 12px;
  padding: 14px 16px;
  border: 1px solid var(--ui-border, #e5dfd5);
  border-radius: 10px;
  background: var(--ui-surface, #ffffff);
}

.import-unit-card.is-disabled {
  opacity: 0.62;
  background: #f5f2eb;
}

.import-unit-top-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.import-unit-enable-check {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-weight: 600;
  font-size: 0.86rem;
  color: var(--ui-text, #26221e);
  cursor: pointer;
}

.import-unit-pills {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.import-pill {
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid #dfd8cd;
  background: #f6f3ed;
  color: #5e564d;
  font-size: 0.74rem;
}

.import-pill.pill-target {
  border-color: #e5c6b7;
  background: #fdf4ef;
  color: #9e4b2c;
}

.import-fields-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
  gap: 10px;
}

.import-field {
  display: grid;
  gap: 5px;
  font-size: 0.78rem;
  color: var(--ui-muted, #6f675e);
}

.import-name-row {
  display: flex;
  gap: 6px;
}

.import-name-row input {
  flex: 1 1 auto;
  min-width: 0;
}

.import-inline-alert {
  margin: 0;
  padding: 7px 10px;
  border-radius: 7px;
  font-size: 0.8rem;
}

.import-inline-alert.tone-error {
  border: 1px solid #e7bbb2;
  background: #fdf1ee;
  color: #a63d30;
}

.import-inline-alert.tone-warn {
  border: 1px solid #ead5aa;
  background: #fff8e8;
  color: #8d621e;
}

.import-tags-block {
  display: grid;
  gap: 8px;
}

.import-tags-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  font-size: 0.78rem;
  color: var(--ui-muted, #6f675e);
}

.import-auto-tag-toggle {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--ui-text, #26221e);
  cursor: pointer;
}

.import-auto-tag-hint {
  color: #8d621e;
  font-size: 0.75rem;
}

.import-tag-chips {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.import-tag-chip {
  min-height: 26px;
  padding: 2px 9px;
  border: 1px solid #dad2c6;
  border-radius: 999px;
  background: #f8f5ef;
  color: #544d45;
  font-size: 0.76rem;
  cursor: pointer;
}

.import-tag-chip:hover {
  border-color: #c8b8a4;
  background: #f2ece2;
}

.import-tag-chip.selected {
  border-color: #c96442;
  background: #c96442;
  color: #ffffff;
}

.import-new-tag-form {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.import-new-tag-form input {
  width: 112px;
  min-height: 26px;
  padding: 2px 8px;
  font-size: 0.76rem;
}

.import-gameroot-guard {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr);
  align-items: start;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid #e5c68a;
  border-radius: 8px;
  background: #fff9eb;
  color: #7c5316;
  font-size: 0.81rem;
  line-height: 1.45;
  cursor: pointer;
}

.import-files-box {
  border: 1px solid #e4ddd2;
  border-radius: 8px;
  background: #fbfaf7;
  overflow: hidden;
}

.import-files-box.special {
  border-color: #e3d3bc;
  background: #fcfaf5;
}

.import-files-box-header {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-bottom: 1px solid #ebe4d9;
}

.import-files-box-header strong {
  display: block;
  font-size: 0.83rem;
  color: var(--ui-text, #26221e);
}

.import-files-toggle {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  padding: 9px 12px;
  border: 0;
  background: transparent;
  color: var(--ui-text, #26221e);
  font-size: 0.82rem;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}

.import-file-check-list {
  margin: 0;
  padding: 6px 8px;
  list-style: none;
  max-height: 240px;
  overflow: auto;
  display: grid;
  gap: 5px;
}

.import-file-check-list li {
  border: 1px solid #ebe4d9;
  border-radius: 6px;
  background: #ffffff;
}

.import-file-row {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr);
  align-items: start;
  gap: 9px;
  padding: 7px 9px;
  cursor: pointer;
}

.import-file-row.compact {
  padding: 5px 9px;
  align-items: center;
}

.import-file-info {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.import-file-title-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.import-file-title-line strong {
  font-size: 0.8rem;
  color: #2c2824;
  word-break: break-all;
}

.import-file-size {
  color: #8b8277;
  font-size: 0.72rem;
}

.import-cat-badge {
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 0.7rem;
  border: 1px solid #d7cfc3;
  background: #f3efe8;
  color: #5e554a;
}

.import-cat-badge.cat-gameRootLoader {
  border-color: #b8d8c9;
  background: #edf7f0;
  color: #227354;
}

.import-cat-badge.cat-unknownExtra {
  border-color: #ead5aa;
  background: #fff8e8;
  color: #8d621e;
}

.import-file-target {
  color: #70675c;
  font-size: 0.74rem;
  word-break: break-all;
}

.import-file-reason {
  color: #595249;
  font-size: 0.75rem;
}

.import-warning-list {
  margin: 0;
  padding-left: 18px;
  color: #8d621e;
  font-size: 0.78rem;
}

.import-muted {
  display: block;
  font-size: 0.76rem;
  color: var(--ui-muted, #6f675e);
}

.import-inline-links {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.import-link-btn {
  min-height: 24px;
  padding: 0 6px;
  border: 0;
  background: transparent;
  color: #b45333;
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
}

.import-link-btn:hover {
  text-decoration: underline;
}

.import-modal-footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 20px;
  border-top: 1px solid var(--ui-border, #e5dfd5);
  background: var(--ui-surface, #ffffff);
}

.import-footer-summary {
  font-size: 0.82rem;
  color: var(--ui-muted, #6f675e);
}

.import-footer-issue {
  color: #a63d30;
  font-weight: 600;
}

.import-footer-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.import-primary-btn {
  min-height: 34px;
  padding: 0 14px;
  border: 1px solid #b55233;
  border-radius: 7px;
  background: #c96442;
  color: #ffffff;
  font-size: 0.83rem;
  font-weight: 600;
  cursor: pointer;
}

.import-primary-btn:hover:not(:disabled) {
  background: #b75636;
}

.import-primary-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.import-secondary-btn {
  min-height: 34px;
  padding: 0 12px;
  border: 1px solid var(--ui-border-strong, #d8d0c4);
  border-radius: 7px;
  background: var(--ui-surface, #ffffff);
  color: var(--ui-text, #26221e);
  font-size: 0.82rem;
  cursor: pointer;
}

.import-secondary-btn.compact {
  min-height: 30px;
  padding: 0 10px;
  white-space: nowrap;
}

.import-alert {
  padding: 12px 14px;
  border-radius: 8px;
  border: 1px solid #e7bbb2;
  background: #fdf1ee;
  color: #a63d30;
  font-size: 0.84rem;
}

.import-alert p {
  margin: 4px 0 0;
}

@media (max-width: 760px) {
  .import-modal-body {
    flex-direction: column;
  }
  .import-queue-sidebar {
    width: 100%;
    max-height: 150px;
    border-right: 0;
    border-bottom: 1px solid var(--ui-border, #e5dfd5);
  }
  .import-fields-grid {
    grid-template-columns: 1fr;
  }
}
</style>
