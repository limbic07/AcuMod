<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { InstalledModSummary } from "../api/modLibrary";
import {
  getStudioPreviewCoverFull,
  type StudioPreviewCoverEntry,
  type StudioPreviewCoverFull,
} from "../api/studioPreview";
import UiIcon from "./UiIcon.vue";

const props = defineProps<{
  mod: InstalledModSummary | null;
  cover: StudioPreviewCoverEntry | null;
  capturing: boolean;
}>();

const emit = defineEmits<{
  close: [];
  recapture: [mod: InstalledModSummary];
  deleteCover: [modId: string];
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
      :aria-label="`实机预览封面：${props.mod.name}`"
      @click.self="emit('close')"
    >
      <div class="studio-cover-lightbox-card">
        <header class="studio-cover-lightbox-header">
          <div class="studio-cover-lightbox-title">
            <h3>{{ props.mod.name }}</h3>
            <p class="studio-cover-lightbox-meta">
              <span v-if="fullCover">{{ fullCover.width }} × {{ fullCover.height }} 实机棚拍</span>
              <span v-else-if="props.cover">{{ props.cover.width }} × {{ props.cover.height }} 实机棚拍</span>
              <span v-if="props.cover?.capturedAtMs">· 拍摄于 {{ formatCapturedAt(props.cover.capturedAtMs) }}</span>
            </p>
          </div>
          <button
            type="button"
            class="studio-cover-close-btn"
            aria-label="关闭大图预览"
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
          <div v-else class="studio-cover-empty">暂无实机封面</div>

          <div v-if="props.capturing" class="studio-cover-busy-overlay">
            <UiIcon name="loader" class="spinning-icon" />
            <span>正在游戏内重拍实机封面…</span>
          </div>
          <div v-else-if="loadingFull && !fullCover" class="studio-cover-loading-badge">
            正在加载高清立绘…
          </div>
        </div>

        <p v-if="loadError" class="studio-cover-error">{{ loadError }}</p>

        <footer class="studio-cover-lightbox-footer">
          <button
            type="button"
            class="studio-cover-btn primary"
            :disabled="props.capturing"
            @click="emit('recapture', props.mod)"
          >
            <UiIcon v-if="props.capturing" name="loader" class="spinning-icon" />
            <UiIcon v-else name="camera" />
            <span>{{ props.capturing ? "拍摄中…" : "重拍实机封面" }}</span>
          </button>
          <button
            type="button"
            class="studio-cover-btn danger"
            :disabled="props.capturing || !props.cover"
            @click="emit('deleteCover', props.mod.id)"
          >
            <UiIcon name="trash" />
            <span>删除封面</span>
          </button>
          <button type="button" class="studio-cover-btn" @click="emit('close')">关闭</button>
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
  background: rgba(10, 14, 22, 0.82);
  backdrop-filter: blur(6px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.studio-cover-lightbox-card {
  width: min(560px, 92vw);
  max-height: 92vh;
  background: #141923;
  color: #f1f5f9;
  border: 1px solid rgba(148, 163, 184, 0.22);
  border-radius: 14px;
  box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.studio-cover-lightbox-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px 10px;
  border-bottom: 1px solid rgba(148, 163, 184, 0.14);
}

.studio-cover-lightbox-title {
  min-width: 0;
}

.studio-cover-lightbox-title h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
  color: #f8fafc;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.studio-cover-lightbox-meta {
  margin: 3px 0 0;
  font-size: 12px;
  color: #94a3b8;
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}

.studio-cover-close-btn {
  border: 1px solid rgba(148, 163, 184, 0.24);
  background: rgba(255, 255, 255, 0.04);
  color: #cbd5e1;
  width: 30px;
  height: 30px;
  border-radius: 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.studio-cover-close-btn:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}

.studio-cover-stage {
  position: relative;
  background: #05070a;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 14px;
  min-height: 360px;
  max-height: 70vh;
}

.studio-cover-image {
  max-width: 100%;
  max-height: 66vh;
  object-fit: contain;
  border-radius: 8px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.6);
}

.studio-cover-image.is-placeholder {
  filter: blur(1px);
  opacity: 0.85;
}

.studio-cover-empty {
  color: #64748b;
  font-size: 13px;
}

.studio-cover-busy-overlay {
  position: absolute;
  inset: 0;
  background: rgba(5, 7, 10, 0.68);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: #e2e8f0;
  font-size: 13px;
}

.studio-cover-loading-badge {
  position: absolute;
  bottom: 18px;
  right: 18px;
  padding: 4px 10px;
  border-radius: 999px;
  background: rgba(15, 23, 42, 0.82);
  color: #cbd5e1;
  font-size: 11px;
}

.studio-cover-error {
  margin: 8px 16px 0;
  font-size: 12px;
  color: #f87171;
}

.studio-cover-lightbox-footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid rgba(148, 163, 184, 0.14);
}

.studio-cover-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 13px;
  border-radius: 8px;
  border: 1px solid rgba(148, 163, 184, 0.25);
  background: rgba(255, 255, 255, 0.06);
  color: #e2e8f0;
  font-size: 12.5px;
  cursor: pointer;
}

.studio-cover-btn:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.13);
}

.studio-cover-btn.primary {
  background: #2563eb;
  border-color: #3b82f6;
  color: #fff;
}

.studio-cover-btn.primary:hover:not(:disabled) {
  background: #1d4ed8;
}

.studio-cover-btn.danger {
  color: #fca5a5;
  border-color: rgba(248, 113, 113, 0.35);
}

.studio-cover-btn.danger:hover:not(:disabled) {
  background: rgba(239, 68, 68, 0.18);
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
