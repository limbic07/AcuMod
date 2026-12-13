<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { InstalledModSummary, ModBranchGroup, ModCategory } from "../api/modLibrary";
import {
  getStudioPreviewCoverFull,
  type StudioPreviewCoverEntry,
  type StudioPreviewCoverFull,
} from "../api/studioPreview";
import { armorTargetDisplayLabel } from "../domain/armorLabels";
import { localizeGameText, type GameTextLanguage } from "../domain/gameText";
import { l, localizeCategoryName, localizeDomainTerm } from "../i18n";
import UiIcon from "./UiIcon.vue";

const props = defineProps<{
  /** 当前打开的单个 MOD（或分支组内默认展示的 MOD）。 */
  mod: InstalledModSummary | null;
  /** 若点击的是分支组折叠卡片，传入分支组及其全部成员。 */
  branchGroup: ModBranchGroup | null;
  branchMods: InstalledModSummary[];
  categories: ModCategory[];
  gameTextLanguage: GameTextLanguage;
  conflictingModIds: Set<string>;
  conflictPartnerNames: Record<string, string[]>;
  studioCovers: Record<string, StudioPreviewCoverEntry>;
  activeModAction: string;
  capturingStudioModId: string;
  openingModFolderId: string;
  busyGlobal: boolean;
  /** 最近一次拍摄失败提示（如当前不在选档界面）。 */
  captureError?: string;
}>();

const emit = defineEmits<{
  close: [];
  enable: [mod: InstalledModSummary];
  disable: [mod: InstalledModSummary];
  uninstall: [mod: InstalledModSummary];
  openFolder: [mod: InstalledModSummary];
  manageRemap: [mod: InstalledModSummary];
  captureStudioCover: [mod: InstalledModSummary];
  deleteStudioCover: [modId: string];
}>();

const selectedBranchModId = ref("");
const fullCover = ref<StudioPreviewCoverFull | null>(null);
const loadingFull = ref(false);

const activeMod = computed<InstalledModSummary | null>(() => {
  if (props.branchGroup && props.branchMods.length) {
    return (
      props.branchMods.find((m) => m.id === selectedBranchModId.value) ??
      props.branchMods.find((m) => m.enabled) ??
      props.branchMods[0] ??
      null
    );
  }
  return props.mod;
});

const activeCover = computed<StudioPreviewCoverEntry | null>(() => {
  const m = activeMod.value;
  return m ? props.studioCovers[m.id] ?? null : null;
});

const isArmorCaptureEligible = computed(() => {
  const m = activeMod.value;
  if (!m) return false;
  return (
    m.originalModelReplacements.some(
      (rep) => rep.modelKind === "armor" && rep.modelId.toLowerCase().startsWith("pl"),
    ) &&
    m.files.some((f) => {
      const p = f.deployRelativePath.replace(/\\/g, "/").toLowerCase();
      return (p.includes("pl/f_equip/pl") || p.includes("pl/m_equip/pl")) && p.endsWith(".mod3");
    })
  );
});

const hasRemappableTarget = computed(() => {
  const m = activeMod.value;
  if (!m) return false;
  return m.originalModelReplacements.some((rep) =>
    ["weapon", "armor", "palicoArmor", "hair", "slinger"].includes(rep.modelKind),
  );
});

const isCapturingActive = computed(
  () => Boolean(activeMod.value && props.capturingStudioModId === activeMod.value.id),
);
const isTogglingActive = computed(
  () => Boolean(activeMod.value && props.activeModAction === activeMod.value.id),
);
const isActionDisabled = computed(
  () => props.busyGlobal || Boolean(props.activeModAction) || Boolean(props.capturingStudioModId),
);

const categoryNames = computed(() => {
  const m = activeMod.value;
  if (!m) return [];
  const byId = new Map(props.categories.map((c) => [c.id, localizeCategoryName(c.name)]));
  return m.categoryIds.map((id) => byId.get(id)).filter((name): name is string => Boolean(name));
});

const conflictSummary = computed(() => {
  const m = activeMod.value;
  if (!m) return "";
  if (m.partiallyOverridden) {
    return l(
      "已启用，部分文件被更高优先级 MOD 覆盖",
      "Enabled; some files are overridden by higher-priority MODs",
    );
  }
  if (!props.conflictingModIds.has(m.id)) {
    return l("当前无启用冲突", "No active conflicts");
  }
  const partners = props.conflictPartnerNames[m.id] ?? [];
  if (!partners.length) return l("存在启用中的文件冲突", "Has active file conflicts");
  const shown = partners.slice(0, 2).join(l("、", ", "));
  return partners.length > 2
    ? l(
        `与 ${shown} 等 ${partners.length} 个 MOD 存在冲突`,
        `Conflicts with ${shown} and ${partners.length - 2} more MOD(s)`,
      )
    : l(`与 ${shown} 存在冲突`, `Conflicts with ${shown}`);
});

function formatReplacement(rep: InstalledModSummary["modelReplacements"][number]) {
  const localize = (value: string) => localizeGameText(value, props.gameTextLanguage);
  const primary = rep.displayNames.length
    ? rep.modelKind === "armor"
      ? armorTargetDisplayLabel(rep.displayNames, rep.modelId, localize)
      : localize(rep.displayNames[0])
    : rep.modelId;
  return `${localizeDomainTerm(rep.subKind || rep.modelKind)} · ${primary}`;
}

async function loadFullCover(modId: string) {
  if (!props.studioCovers[modId]) {
    fullCover.value = null;
    return;
  }
  loadingFull.value = true;
  try {
    fullCover.value = await getStudioPreviewCoverFull(modId);
  } catch {
    fullCover.value = null;
  } finally {
    loadingFull.value = false;
  }
}

watch(
  () => [props.branchGroup?.id ?? "", props.mod?.id ?? ""] as const,
  () => {
    if (props.branchGroup && props.branchMods.length) {
      selectedBranchModId.value =
        props.branchMods.find((m) => m.enabled)?.id ?? props.branchMods[0].id;
    } else {
      selectedBranchModId.value = props.mod?.id ?? "";
    }
  },
  { immediate: true },
);

watch(
  () => [activeMod.value?.id ?? "", activeCover.value?.capturedAtMs ?? 0] as const,
  ([modId]) => {
    if (!modId) {
      fullCover.value = null;
      return;
    }
    void loadFullCover(modId);
  },
  { immediate: true },
);

function handleKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && (props.mod || props.branchGroup)) {
    emit("close");
  }
}

onMounted(() => {
  window.addEventListener("keydown", handleKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleKeydown);
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="activeMod"
      class="mod-detail-backdrop"
      role="dialog"
      aria-modal="true"
      :aria-label="l(`MOD 详情：${activeMod.name}`, `MOD details: ${activeMod.name}`)"
      @click.self="emit('close')"
    >
      <div class="mod-detail-modal">
        <header class="mod-detail-header">
          <div class="mod-detail-heading">
            <div class="mod-detail-title-line">
              <h3>{{ props.branchGroup ? props.branchGroup.name : activeMod.name }}</h3>
              <span v-if="props.branchGroup" class="mod-detail-pill branch">
                {{ l(`分支组 · ${props.branchMods.length} 项`, `Branch Group · ${props.branchMods.length}`) }}
              </span>
              <span class="mod-detail-pill" :class="activeMod.enabled ? 'enabled' : 'disabled'">
                {{ activeMod.enabled ? l("已启用", "Enabled") : l("未启用", "Disabled") }}
              </span>
            </div>
            <p v-if="props.branchGroup" class="mod-detail-subtitle">
              {{ l(`当前查看分支：${activeMod.name}`, `Viewing branch: ${activeMod.name}`) }}
            </p>
          </div>
          <button
            type="button"
            class="mod-detail-close"
            :aria-label="l('关闭 MOD 详情', 'Close MOD details')"
            @click="emit('close')"
          >
            <UiIcon name="close" />
          </button>
        </header>

        <div v-if="props.branchGroup && props.branchMods.length > 1" class="branch-switcher">
          <button
            v-for="branch in props.branchMods"
            :key="branch.id"
            type="button"
            class="branch-chip"
            :class="{ active: branch.id === activeMod.id, enabled: branch.enabled }"
            @click="selectedBranchModId = branch.id"
          >
            <span class="branch-dot" aria-hidden="true"></span>
            <span class="branch-chip-name">{{ branch.name }}</span>
          </button>
        </div>

        <div class="mod-detail-body">
          <div class="mod-detail-cover-col">
            <div class="mod-detail-cover-stage">
              <img
                v-if="fullCover?.fullDataUrl"
                :src="fullCover.fullDataUrl"
                :alt="activeMod.name"
                class="mod-detail-cover-img"
              />
              <img
                v-else-if="activeCover?.thumbDataUrl"
                :src="activeCover.thumbDataUrl"
                :alt="activeMod.name"
                class="mod-detail-cover-img is-placeholder"
              />
              <div v-else class="mod-detail-cover-empty">
                <UiIcon name="gallery" class="empty-glyph" />
                <span>{{ activeMod.name }}</span>
                <small>{{ l("暂无实机外观封面", "No in-game cover yet") }}</small>
              </div>

              <div v-if="isCapturingActive" class="mod-detail-busy-mask">
                <UiIcon name="loader" class="spinning-icon" />
                <span>{{ l("正在游戏内拍摄实机封面…", "Capturing in-game cover...") }}</span>
              </div>
              <span v-else-if="loadingFull && !fullCover && activeCover" class="mod-detail-hd-badge">
                {{ l("加载高清图中…", "Loading HD cover...") }}
              </span>
            </div>

            <div class="mod-detail-cover-actions">
              <button
                v-if="isArmorCaptureEligible"
                type="button"
                class="detail-btn"
                :disabled="isActionDisabled"
                @click="emit('captureStudioCover', activeMod)"
              >
                <UiIcon v-if="isCapturingActive" name="loader" class="spinning-icon" />
                <UiIcon v-else name="camera" />
                <span>{{ activeCover ? l("重拍封面", "Recapture") : l("拍实机封面", "Capture Cover") }}</span>
              </button>
              <button
                v-if="activeCover"
                type="button"
                class="detail-btn danger"
                :disabled="isActionDisabled"
                @click="emit('deleteStudioCover', activeMod.id)"
              >
                <UiIcon name="trash" />
                <span>{{ l("删除封面", "Delete Cover") }}</span>
              </button>
            </div>
            <p v-if="props.captureError" class="mod-detail-capture-error">
              {{ props.captureError }}
            </p>
          </div>

          <div class="mod-detail-info-col">
            <div class="mod-detail-primary-actions">
              <button
                type="button"
                class="detail-btn primary"
                :class="{ 'is-enabled': activeMod.enabled }"
                :disabled="isActionDisabled"
                @click="activeMod.enabled ? emit('disable', activeMod) : emit('enable', activeMod)"
              >
                <UiIcon v-if="isTogglingActive" name="loader" class="spinning-icon" />
                <UiIcon v-else name="power" />
                <span>{{ activeMod.enabled ? l("禁用此 MOD", "Disable MOD") : l("启用此 MOD", "Enable MOD") }}</span>
              </button>
              <button
                v-if="hasRemappableTarget"
                type="button"
                class="detail-btn"
                :disabled="isActionDisabled"
                @click="emit('manageRemap', activeMod)"
              >
                <UiIcon name="swap" />
                <span>{{ l("模型改绑", "Remap Model") }}</span>
              </button>
              <button
                type="button"
                class="detail-btn"
                :disabled="isActionDisabled || props.openingModFolderId === activeMod.id"
                @click="emit('openFolder', activeMod)"
              >
                <UiIcon name="folder" />
                <span>{{ l("打开目录", "Open Folder") }}</span>
              </button>
              <button
                type="button"
                class="detail-btn danger"
                :disabled="isActionDisabled"
                @click="emit('uninstall', activeMod)"
              >
                <UiIcon name="trash" />
                <span>{{ l("卸载", "Uninstall") }}</span>
              </button>
            </div>

            <dl class="mod-detail-facts">
              <div>
                <dt>{{ l("分类", "Categories") }}</dt>
                <dd>{{ categoryNames.length ? categoryNames.join(l("、", ", ")) : l("未分类", "Uncategorized") }}</dd>
              </div>
              <div>
                <dt>{{ l("冲突状态", "Conflicts") }}</dt>
                <dd :class="{ 'is-warn': props.conflictingModIds.has(activeMod.id) || activeMod.partiallyOverridden }">
                  {{ conflictSummary }}
                </dd>
              </div>
              <div>
                <dt>{{ l("原始名称", "Original Name") }}</dt>
                <dd>{{ activeMod.originalName }}</dd>
              </div>
              <div>
                <dt>{{ l("备注", "Note") }}</dt>
                <dd>{{ activeMod.note || l("无备注", "No note") }}</dd>
              </div>
              <div>
                <dt>{{ l("文件数量", "Files") }}</dt>
                <dd>{{ l(`${activeMod.fileCount} 个文件`, `${activeMod.fileCount} file(s)`) }}</dd>
              </div>
            </dl>

            <section class="mod-detail-section">
              <h4>{{ l("替换目标", "Replacement Targets") }}</h4>
              <ul v-if="activeMod.modelReplacements.length" class="replacement-list">
                <li
                  v-for="rep in activeMod.modelReplacements"
                  :key="`${rep.modelKind}-${rep.modelId}`"
                >
                  {{ formatReplacement(rep) }}
                </li>
              </ul>
              <p v-else class="detail-muted">{{ l("未识别到游戏内替换目标。", "No in-game replacement targets detected.") }}</p>
            </section>

            <details class="mod-detail-files">
              <summary>{{ l(`查看文件清单（${activeMod.fileCount}）`, `View file list (${activeMod.fileCount})`) }}</summary>
              <ul>
                <li v-for="file in activeMod.files" :key="file.deployRelativePath">
                  {{ file.deployRelativePath }}
                </li>
              </ul>
            </details>
          </div>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.mod-detail-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1180;
  background: rgba(45, 42, 38, 0.45);
  backdrop-filter: blur(5px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.mod-detail-modal {
  width: min(860px, 94vw);
  max-height: 90vh;
  background: var(--ui-surface);
  color: var(--ui-text);
  border: 1px solid var(--ui-border);
  border-radius: 12px;
  box-shadow: 0 22px 58px rgba(45, 42, 38, 0.22);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.mod-detail-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 15px 18px 12px;
  background: var(--ui-surface-raised);
  border-bottom: 1px solid var(--ui-border);
}

.mod-detail-heading {
  min-width: 0;
}

.mod-detail-title-line {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.mod-detail-title-line h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 640;
  color: var(--ui-text);
}

.mod-detail-subtitle {
  margin: 4px 0 0;
  font-size: 12.5px;
  color: var(--ui-muted);
}

.mod-detail-pill {
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11.5px;
  font-weight: 600;
}

.mod-detail-pill.enabled {
  background: var(--ui-green-soft);
  color: var(--ui-green);
  border: 1px solid rgba(154, 101, 72, 0.32);
}

.mod-detail-pill.disabled {
  background: #efede7;
  color: var(--ui-muted);
  border: 1px solid var(--ui-border);
}

.mod-detail-pill.branch {
  background: var(--ui-accent-soft);
  color: #9e4b30;
  border: 1px solid rgba(217, 119, 87, 0.32);
}

.mod-detail-close {
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text-soft);
  width: 30px;
  height: 30px;
  border-radius: var(--ui-radius);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.mod-detail-close:hover {
  background: var(--ui-surface-hover);
  color: var(--ui-text);
}

.branch-switcher {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
  padding: 10px 18px;
  border-bottom: 1px solid var(--ui-border);
  background: var(--ui-canvas);
}

.branch-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 240px;
  padding: 5px 10px;
  border-radius: var(--ui-radius);
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text-soft);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}

.branch-chip:hover {
  background: var(--ui-surface-hover);
}

.branch-chip.active {
  border-color: var(--ui-accent);
  background: var(--ui-accent-soft);
  color: #8f472e;
  font-weight: 600;
}

.branch-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #c7c1b6;
  flex: none;
}

.branch-chip.enabled .branch-dot {
  background: var(--ui-accent);
}

.branch-chip-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.mod-detail-body {
  display: grid;
  grid-template-columns: 270px minmax(0, 1fr);
  gap: 18px;
  padding: 16px 18px 18px;
  overflow-y: auto;
  background: var(--ui-surface);
}

.mod-detail-cover-col {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.mod-detail-cover-stage {
  position: relative;
  width: 100%;
  aspect-ratio: 2 / 3;
  border-radius: 10px;
  overflow: hidden;
  background: #f1efe8;
  border: 1px solid var(--ui-border);
  display: flex;
  align-items: center;
  justify-content: center;
}

.mod-detail-cover-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
  background: #141312;
}

.mod-detail-cover-img.is-placeholder {
  filter: blur(1px);
  opacity: 0.88;
}

.mod-detail-cover-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 20px;
  text-align: center;
  color: var(--ui-muted);
  background: linear-gradient(155deg, #f5f3ec 0%, #eae6dc 100%);
  width: 100%;
  height: 100%;
}

.empty-glyph {
  width: 34px;
  height: 34px;
  color: var(--ui-dim);
  opacity: 0.75;
}

.mod-detail-cover-empty span {
  font-size: 13px;
  color: var(--ui-text-soft);
  word-break: break-word;
}

.mod-detail-cover-empty small {
  font-size: 11.5px;
  color: var(--ui-dim);
}

.mod-detail-busy-mask {
  position: absolute;
  inset: 0;
  background: rgba(247, 246, 242, 0.84);
  backdrop-filter: blur(3px);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  font-size: 12.5px;
  color: var(--ui-text);
}

.mod-detail-hd-badge {
  position: absolute;
  bottom: 10px;
  right: 10px;
  padding: 3px 8px;
  border-radius: 999px;
  border: 1px solid var(--ui-border);
  background: rgba(255, 255, 255, 0.92);
  color: var(--ui-text-soft);
  font-size: 11px;
}

.mod-detail-cover-actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}

.mod-detail-capture-error {
  margin: 0;
  padding: 8px 10px;
  border: 1px solid rgba(186, 91, 81, 0.32);
  border-radius: 8px;
  background: rgba(186, 91, 81, 0.08);
  color: var(--ui-red);
  font-size: 0.78rem;
  line-height: 1.45;
}

.mod-detail-info-col {
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
}

.mod-detail-primary-actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}

.detail-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border-radius: var(--ui-radius);
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text-soft);
  font: inherit;
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}

.detail-btn:hover:not(:disabled) {
  background: var(--ui-surface-hover);
  color: var(--ui-text);
}

.detail-btn.primary {
  background: var(--ui-accent);
  border-color: var(--ui-accent);
  color: #ffffff;
}

.detail-btn.primary:hover:not(:disabled) {
  background: var(--ui-accent-hover);
  border-color: var(--ui-accent-hover);
  color: #ffffff;
}

.detail-btn.primary.is-enabled {
  background: var(--ui-green-soft);
  border-color: rgba(154, 101, 72, 0.35);
  color: var(--ui-green);
}

.detail-btn.primary.is-enabled:hover:not(:disabled) {
  background: rgba(154, 101, 72, 0.18);
  color: #7c4d34;
}

.detail-btn.danger {
  background: var(--ui-red-soft);
  border-color: rgba(186, 91, 81, 0.35);
  color: var(--ui-red);
}

.detail-btn.danger:hover:not(:disabled) {
  background: rgba(186, 91, 81, 0.18);
  color: #9e433a;
}

.detail-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.mod-detail-facts {
  margin: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 14px;
  padding: 12px;
  border-radius: 8px;
  background: var(--ui-surface-raised);
  border: 1px solid var(--ui-border);
}

.mod-detail-facts dt {
  font-size: 11.5px;
  color: var(--ui-muted);
  margin-bottom: 2px;
}

.mod-detail-facts dd {
  margin: 0;
  font-size: 13px;
  color: var(--ui-text);
  word-break: break-word;
}

.mod-detail-facts dd.is-warn {
  color: var(--ui-yellow);
}

.mod-detail-section h4 {
  margin: 0 0 6px;
  font-size: 12.5px;
  color: var(--ui-muted);
}

.replacement-list {
  margin: 0;
  padding-left: 16px;
  display: grid;
  gap: 4px;
  font-size: 12.5px;
  color: var(--ui-text-soft);
}

.detail-muted {
  margin: 0;
  font-size: 12.5px;
  color: var(--ui-dim);
}

.mod-detail-files {
  border-top: 1px solid var(--ui-border);
  padding-top: 10px;
  font-size: 12px;
  color: var(--ui-muted);
}

.mod-detail-files summary {
  cursor: pointer;
  user-select: none;
}

.mod-detail-files ul {
  margin: 8px 0 0;
  padding-left: 16px;
  max-height: 150px;
  overflow-y: auto;
  display: grid;
  gap: 3px;
  color: var(--ui-text-soft);
}

.spinning-icon {
  animation: detail-spin 0.9s linear infinite;
}

@keyframes detail-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 720px) {
  .mod-detail-body {
    grid-template-columns: 1fr;
  }
}
</style>
