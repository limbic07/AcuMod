<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { InstalledModSummary } from "../api/modLibrary";
import {
  getStudioPreviewCoverFull,
  type StudioPreviewCoverEntry,
  type StudioPreviewCoverFull,
} from "../api/studioPreview";
import { l } from "../i18n";
import UiIcon from "./UiIcon.vue";

const props = defineProps<{
  mod: InstalledModSummary | null;
  cover: StudioPreviewCoverEntry | null;
  capturing: boolean;
  togglingEnabled?: boolean;
  /** 最近一次单套重拍失败提示（如当前不在选档界面）。 */
  captureError?: string;
}>();

const emit = defineEmits<{
  close: [];
  recapture: [mod: InstalledModSummary];
  deleteCover: [modId: string];
  enable: [mod: InstalledModSummary];
  disable: [mod: InstalledModSummary];
}>();

const fullCover = ref<StudioPreviewCoverFull | null>(null);
const loadingFull = ref(false);
const loadError = ref("");

async function loadFullImage(modId: string) {
  loadingFull.value = true;
  loadError.value = "";
  try {
    fullCover.value = await getStudioPreviewCoverFull(modId);
  } catch (error) {
    fullCover.value = null;
    loadError.value = error instanceof Error ? error.message : String(error);
  } finally {
    loadingFull.value = false;
  }
}

watch(
  () => [props.mod?.id ?? "", props.cover?.capturedAtMs ?? 0] as const,
  ([modId]) => {
    if (!modId) {
      fullCover.value = null;
      loadError.value = "";
      return;
    }
    void loadFullImage(modId);
  },
  { immediate: true },
);

function handleKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && props.mod) {
    emit("close");
  }
}

function formatCapturedAt(ms: number) {
  if (!ms) return "";
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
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
      v-if="props.mod"
      class="studio-cover-lightbox-backdrop"
      role="dialog"
      aria-modal="true"
      :aria-label="l(`实机预览封面：${props.mod.name}`, `In-game preview cover: ${props.mod.name}`)"
      @click.self="emit('close')"
    >
      <div class="studio-cover-lightbox-card">
        <header class="studio-cover-lightbox-header">
          <div class="studio-cover-lightbox-title">
            <div class="studio-cover-title-row">
              <h3>{{ props.mod.name }}</h3>
              <span
                class="studio-cover-status-pill"
                :class="props.mod.enabled ? 'is-enabled' : 'is-disabled'"
              >
                {{ props.mod.enabled ? l("已启用", "Enabled") : l("未启用", "Disabled") }}
              </span>
            </div>
            <p class="studio-cover-lightbox-meta">
              <span v-if="fullCover">{{ fullCover.width }} × {{ fullCover.height }} {{ l("实机棚拍", "In-Game Capture") }}</span>
              <span v-else-if="props.cover">{{ props.cover.width }} × {{ props.cover.height }} {{ l("实机棚拍", "In-Game Capture") }}</span>
              <span v-if="props.cover?.capturedAtMs">· {{ l("拍摄于", "Captured") }} {{ formatCapturedAt(props.cover.capturedAtMs) }}</span>
            </p>
          </div>
          <button
            type="button"
            class="studio-cover-close-btn"
            :aria-label="l('关闭大图预览', 'Close preview')"
            @click="emit('close')"
          >
            <UiIcon name="close" />
          </button>
        </header>

        <div class="studio-cover-stage">
          <img
            v-if="fullCover?.fullDataUrl"
            :src="fullCover.fullDataUrl"
            :alt="props.mod.name"
            class="studio-cover-image"
          />
          <img
            v-else-if="props.cover?.thumbDataUrl"
            :src="props.cover.thumbDataUrl"
            :alt="props.mod.name"
            class="studio-cover-image is-placeholder"
          />
          <div v-else class="studio-cover-empty">{{ l("暂无实机封面", "No in-game cover yet") }}</div>

          <div v-if="props.capturing" class="studio-cover-busy-overlay">
            <UiIcon name="loader" class="spinning-icon" />
            <span>{{ l("正在游戏内重拍实机封面…", "Recapturing cover in-game...") }}</span>
          </div>
          <div v-else-if="loadingFull && !fullCover" class="studio-cover-loading-badge">
            {{ l("正在加载高清立绘…", "Loading HD cover...") }}
          </div>
        </div>

        <p v-if="loadError || props.captureError" class="studio-cover-error">
          {{ loadError || props.captureError }}
        </p>

        <footer class="studio-cover-lightbox-footer">
          <button
            type="button"
            class="studio-cover-btn toggle"
            :class="{ 'is-enabled': props.mod.enabled }"
            :disabled="props.capturing || props.togglingEnabled"
            @click="props.mod.enabled ? emit('disable', props.mod) : emit('enable', props.mod)"
          >
            <UiIcon v-if="props.togglingEnabled" name="loader" class="spinning-icon" />
            <UiIcon v-else name="power" />
            <span>{{ props.mod.enabled ? l("禁用此 MOD", "Disable MOD") : l("启用此 MOD", "Enable MOD") }}</span>
          </button>
          <button
            type="button"
            class="studio-cover-btn primary"
            :disabled="props.capturing || props.togglingEnabled"
            @click="emit('recapture', props.mod)"
          >
            <UiIcon v-if="props.capturing" name="loader" class="spinning-icon" />
            <UiIcon v-else name="camera" />
            <span>{{ props.capturing ? l("拍摄中…", "Capturing...") : l("重拍封面", "Recapture") }}</span>
          </button>
          <button
            type="button"
            class="studio-cover-btn danger"
            :disabled="props.capturing || props.togglingEnabled || !props.cover"
            @click="emit('deleteCover', props.mod.id)"
          >
            <UiIcon name="trash" />
            <span>{{ l("删除封面", "Delete Cover") }}</span>
          </button>
          <button type="button" class="studio-cover-btn" @click="emit('close')">{{ l("关闭", "Close") }}</button>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.studio-cover-lightbox-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1200;
  background: rgba(45, 42, 38, 0.46);
  backdrop-filter: blur(5px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.studio-cover-lightbox-card {
  width: min(560px, 92vw);
  max-height: 92vh;
  background: var(--ui-surface);
  color: var(--ui-text);
  border: 1px solid var(--ui-border);
  border-radius: 12px;
  box-shadow: 0 20px 54px rgba(45, 42, 38, 0.22);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.studio-cover-lightbox-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px 11px;
  background: var(--ui-surface-raised);
  border-bottom: 1px solid var(--ui-border);
}

.studio-cover-lightbox-title {
  min-width: 0;
}

.studio-cover-lightbox-title h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 640;
  color: var(--ui-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.studio-cover-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.studio-cover-status-pill {
  flex: none;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
}

.studio-cover-status-pill.is-enabled {
  background: var(--ui-green-soft);
  color: var(--ui-green);
  border: 1px solid rgba(154, 101, 72, 0.32);
}

.studio-cover-status-pill.is-disabled {
  background: #efede7;
  color: var(--ui-muted);
  border: 1px solid var(--ui-border);
}

.studio-cover-lightbox-meta {
  margin: 3px 0 0;
  font-size: 12px;
  color: var(--ui-muted);
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

.studio-cover-close-btn {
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

.studio-cover-close-btn:hover {
  background: var(--ui-surface-hover);
  color: var(--ui-text);
}

.studio-cover-stage {
  position: relative;
  background: var(--ui-canvas);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  min-height: 360px;
  max-height: 70vh;
}

.studio-cover-image {
  max-width: 100%;
  max-height: 64vh;
  object-fit: contain;
  border-radius: 8px;
  border: 1px solid var(--ui-border);
  box-shadow: 0 10px 28px rgba(45, 42, 38, 0.16);
  background: #141312;
}

.studio-cover-image.is-placeholder {
  filter: blur(1px);
  opacity: 0.88;
}

.studio-cover-empty {
  color: var(--ui-dim);
  font-size: 13px;
}

.studio-cover-busy-overlay {
  position: absolute;
  inset: 0;
  background: rgba(247, 246, 242, 0.84);
  backdrop-filter: blur(3px);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: var(--ui-text);
  font-size: 13px;
}

.studio-cover-loading-badge {
  position: absolute;
  bottom: 22px;
  right: 22px;
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid var(--ui-border);
  background: rgba(255, 255, 255, 0.92);
  color: var(--ui-text-soft);
  font-size: 11px;
}

.studio-cover-error {
  margin: 8px 16px 0;
  font-size: 12px;
  color: var(--ui-red);
}

.studio-cover-lightbox-footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  background: var(--ui-surface-raised);
  border-top: 1px solid var(--ui-border);
}

.studio-cover-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 13px;
  border-radius: var(--ui-radius);
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text-soft);
  font: inherit;
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}

.studio-cover-btn:hover:not(:disabled) {
  background: var(--ui-surface-hover);
  color: var(--ui-text);
}

.studio-cover-btn.primary {
  background: var(--ui-accent);
  border-color: var(--ui-accent);
  color: #ffffff;
}

.studio-cover-btn.primary:hover:not(:disabled) {
  background: var(--ui-accent-hover);
  border-color: var(--ui-accent-hover);
  color: #ffffff;
}

.studio-cover-btn.toggle {
  margin-right: auto;
  background: var(--ui-green-soft);
  border-color: rgba(154, 101, 72, 0.35);
  color: var(--ui-green);
}

.studio-cover-btn.toggle:hover:not(:disabled) {
  background: rgba(154, 101, 72, 0.18);
  color: #7c4d34;
}

.studio-cover-btn.toggle.is-enabled {
  background: var(--ui-surface);
  border-color: var(--ui-border-strong);
  color: var(--ui-text-soft);
}

.studio-cover-btn.danger {
  background: var(--ui-red-soft);
  border-color: rgba(186, 91, 81, 0.34);
  color: var(--ui-red);
}

.studio-cover-btn.danger:hover:not(:disabled) {
  background: rgba(186, 91, 81, 0.18);
  color: #9e433a;
}

.studio-cover-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.spinning-icon {
  animation: studio-spin 0.9s linear infinite;
}

@keyframes studio-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
