<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { l } from "../i18n";
import UiIcon from "./UiIcon.vue";

const appWindow = getCurrentWindow();
const isMaximized = ref(false);
let unlistenResize: (() => void) | null = null;

async function syncMaximizedState() {
  try {
    isMaximized.value = await appWindow.isMaximized();
  } catch {
    // 忽略非桌面环境或窗口初始化瞬间的状态读取异常
  }
}

async function minimizeWindow() {
  try {
    await appWindow.minimize();
  } catch {
    // 忽略窗口控制异常
  }
}

async function toggleMaximizeWindow() {
  try {
    await appWindow.toggleMaximize();
    await syncMaximizedState();
  } catch {
    // 忽略窗口控制异常
  }
}

async function closeWindow() {
  try {
    await appWindow.close();
  } catch {
    // 若有后台关键操作阻塞关闭，后端 CloseRequested 守卫会拦截
  }
}

onMounted(async () => {
  await syncMaximizedState();
  try {
    unlistenResize = await appWindow.onResized(() => {
      void syncMaximizedState();
    });
  } catch {
    // 忽略监听注册异常
  }
});

onBeforeUnmount(() => {
  if (unlistenResize) {
    unlistenResize();
    unlistenResize = null;
  }
});
</script>

<template>
  <div class="window-titlebar" data-tauri-drag-region @dblclick="toggleMaximizeWindow">
    <div class="titlebar-brand" data-tauri-drag-region>
      <span class="titlebar-icon" aria-hidden="true">
        <UiIcon name="layers" />
      </span>
      <span class="titlebar-title" data-tauri-drag-region>Acumen MOD Manager</span>
    </div>

    <div class="titlebar-controls">
      <button
        type="button"
        class="titlebar-btn"
        :aria-label="l('最小化', 'Minimize')"
        :title="l('最小化', 'Minimize')"
        @click.stop="minimizeWindow"
      >
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2 6h8" />
        </svg>
      </button>
      <button
        type="button"
        class="titlebar-btn"
        :aria-label="isMaximized ? l('向下还原', 'Restore') : l('最大化', 'Maximize')"
        :title="isMaximized ? l('向下还原', 'Restore') : l('最大化', 'Maximize')"
        @click.stop="toggleMaximizeWindow"
      >
        <svg v-if="!isMaximized" viewBox="0 0 12 12" aria-hidden="true">
          <rect x="2" y="2" width="8" height="8" rx="1" />
        </svg>
        <svg v-else viewBox="0 0 12 12" aria-hidden="true">
          <rect x="2" y="3.5" width="6.5" height="6.5" rx="0.8" />
          <path d="M4 3.5V2.2c0-.4.3-.7.7-.7h5.1c.4 0 .7.3.7.7v5.1c0 .4-.3.7-.7.7H8.5" />
        </svg>
      </button>
      <button
        type="button"
        class="titlebar-btn close"
        :aria-label="l('关闭', 'Close')"
        :title="l('关闭', 'Close')"
        @click.stop="closeWindow"
      >
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2.5 2.5 9.5 9.5M9.5 2.5l-7 7" />
        </svg>
      </button>
    </div>
  </div>
</template>

<style scoped>
.window-titlebar {
  display: flex;
  height: 34px;
  min-height: 34px;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  padding-left: 12px;
  border-bottom: 1px solid var(--ui-border);
  background: var(--ui-sidebar);
  color: var(--ui-text-soft);
  user-select: none;
  -webkit-user-select: none;
}

.titlebar-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  height: 100%;
}

.titlebar-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: var(--ui-accent);
}

.titlebar-icon :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.titlebar-title {
  color: var(--ui-text-soft);
  font-size: 0.78rem;
  font-weight: 620;
  letter-spacing: 0.01em;
  white-space: nowrap;
}

.titlebar-controls {
  display: flex;
  height: 100%;
  align-items: stretch;
  flex: none;
}

.titlebar-btn {
  display: grid;
  width: 44px;
  height: 100%;
  min-height: 0;
  padding: 0;
  place-items: center;
  border: 0 !important;
  border-radius: 0;
  color: var(--ui-muted) !important;
  background: transparent !important;
  cursor: pointer;
  transition: background 120ms ease, color 120ms ease;
}

.titlebar-btn svg {
  width: 11px;
  height: 11px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.3;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.titlebar-btn:hover {
  color: var(--ui-text) !important;
  background: #e5e1d7 !important;
}

.titlebar-btn.close:hover {
  color: #ffffff !important;
  background: #d64545 !important;
}
</style>
