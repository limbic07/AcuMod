<script setup lang="ts">
import { computed } from "vue";
import type { WorkspaceView } from "./AppSidebar.vue";
import { l } from "../i18n";
import UiIcon from "./UiIcon.vue";

defineProps<{
  activeView: WorkspaceView;
  isRefreshing: boolean;
}>();

defineEmits<{
  refresh: [];
}>();

const pageCopy = computed<Record<WorkspaceView, { title: string; description: string }>>(() => ({
  library: {
    title: l("MOD 库", "MOD Library"),
    description: "",
  },
  conflicts: {
    title: l("冲突管理", "Conflict Manager"),
    description: l(
      "按全局优先级排序冲突 MOD，并查看每个冲突位置与文件生效归属。",
      "Sort conflicting MODs by global priority and inspect every conflict location and winning file.",
    ),
  },
  appearance: {
    title: l("外观预览", "Appearance Gallery"),
    description: l(
      "集中浏览实机棚拍外观封面，并管理一键补拍与原生预览插件。",
      "Browse in-game studio armor covers and manage one-click batch capture and the preview plugin.",
    ),
  },
  agent: {
    title: "AcuAI",
    description: l(
      "用自然语言查询、启停、调整冲突或搜索 MHW MOD 页面。",
      "Query, toggle, resolve conflicts, or search MHW MOD pages with natural language.",
    ),
  },
  settings: {
    title: l("设置", "Settings"),
    description: l(
      "管理语言、游戏目录、旧盒子迁移、AI 配置与桌面应用状态。",
      "Manage language, game directory, legacy box migration, AI settings, and app status.",
    ),
  },
}));
</script>

<template>
  <header class="workspace-topbar">
    <div class="page-copy">
      <div class="page-title-bar">
        <p>
          <strong>{{ pageCopy[activeView].title }}</strong>
        </p>
        <slot name="title-extra" />
      </div>
      <span v-if="pageCopy[activeView].description" class="page-subtitle">
        {{ pageCopy[activeView].description }}
      </span>
    </div>

    <div class="topbar-actions">
      <slot name="actions" />
      <button
        type="button"
        class="icon-action"
        :disabled="isRefreshing"
        :aria-label="isRefreshing ? l('刷新中', 'Refreshing') : l('刷新 MOD 库', 'Refresh MOD Library')"
        :title="isRefreshing ? l('刷新中', 'Refreshing') : l('刷新 MOD 库', 'Refresh MOD Library')"
        @click="$emit('refresh')"
      >
        <UiIcon name="refresh" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.workspace-topbar {
  position: relative;
  z-index: 20;
  display: flex;
  width: 100%;
  max-width: 100%;
  min-width: 0;
  min-height: 52px;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 8px 18px;
  border-bottom: 1px solid var(--ui-border);
  background: var(--ui-canvas);
}

.workspace-topbar p,
.workspace-topbar span {
  margin: 0;
}

.page-copy {
  flex: 0 0 auto;
}

.page-title-bar {
  display: flex;
  align-items: center;
  gap: 10px;
}

.page-copy p {
  display: flex;
  align-items: baseline;
  gap: 7px;
  color: var(--ui-muted);
  font-size: 0.94rem;
  white-space: nowrap;
}

.page-copy p i {
  color: var(--ui-dim);
  font-style: normal;
}

.page-copy p strong {
  color: var(--ui-text);
  font-size: 1.12rem;
  font-weight: 700;
}

.page-subtitle {
  display: block;
  margin-top: 2px;
  color: var(--ui-dim);
  font-size: 0.75rem;
}

.topbar-actions {
  display: flex;
  min-width: 0;
  flex: 1 1 auto;
  align-items: center;
  justify-content: flex-end;
  gap: 7px;
}

.icon-action {
  display: grid;
  width: 32px;
  min-height: 32px;
  flex: none;
  padding: 0;
  place-items: center;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  background: var(--ui-surface);
  color: var(--ui-muted);
  cursor: pointer;
}

.icon-action:hover:not(:disabled) {
  border-color: #c5b5a8;
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

.icon-action:disabled {
  color: var(--ui-dim);
  opacity: 0.55;
  cursor: not-allowed;
}

@media (max-width: 900px) {
  .workspace-topbar {
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px 12px;
  }

  .topbar-actions {
    flex-wrap: wrap;
    justify-content: flex-start;
  }
}
</style>
