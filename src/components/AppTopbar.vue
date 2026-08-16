<script setup lang="ts">
import type { WorkspaceView } from "./AppSidebar.vue";
import UiIcon from "./UiIcon.vue";

defineProps<{
  activeView: WorkspaceView;
  modCount: number;
  enabledModCount: number;
  isRefreshing: boolean;
  agentOpen: boolean;
  gameStatusLabel: string;
  gameStatusClass: string;
  gamePath: string | null;
}>();

defineEmits<{
  refresh: [];
  toggleAgent: [];
}>();

const pageCopy: Record<WorkspaceView, { title: string; description: string }> = {
  library: {
    title: "MOD 库",
    description: "管理本地 MOD、部署状态和识别结果。",
  },
  import: {
    title: "导入 MOD",
    description: "识别文件夹或压缩包后再写入本地 MOD 库。",
  },
  conflicts: {
    title: "冲突管理",
    description: "调整已启用 MOD 的覆盖顺序。",
  },
  settings: {
    title: "设置",
    description: "确认游戏目录和桌面应用状态。",
  },
};
</script>

<template>
  <header class="workspace-topbar">
    <div class="page-copy">
      <p><span>Acumod</span><i>/</i><strong>{{ pageCopy[activeView].title }}</strong></p>
      <span>{{ pageCopy[activeView].description }}</span>
    </div>

    <div class="topbar-actions">
      <button
        type="button"
        class="icon-action"
        :disabled="isRefreshing"
        :aria-label="isRefreshing ? '刷新中' : '刷新当前工作区'"
        :title="isRefreshing ? '刷新中' : '刷新当前工作区'"
        @click="$emit('refresh')"
      >
        <UiIcon name="refresh" />
      </button>
      <button type="button" class="agent-action" @click="$emit('toggleAgent')">
        <UiIcon name="sparkles" />{{ agentOpen ? "收起 AcuAI" : "AcuAI" }}
      </button>
    </div>
  </header>
  <div class="workspace-status-strip">
    <span class="status-dot" :class="gameStatusClass" aria-hidden="true"></span>
    <strong>游戏目录{{ gameStatusLabel }}</strong>
    <span class="status-path" :title="gamePath ?? '尚未设置游戏目录'">
      {{ gamePath ?? "尚未设置游戏目录" }}
    </span>
    <span class="status-spacer"></span>
    <span>已安装 {{ modCount }}</span>
    <i aria-hidden="true">·</i>
    <span>已启用 {{ enabledModCount }}</span>
  </div>
</template>

<style scoped>
.workspace-topbar {
  display: flex;
  width: 100%;
  max-width: 100%;
  min-width: 0;
  min-height: 54px;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  padding: 7px 20px;
  border-bottom: 1px solid var(--ui-border);
  background: var(--ui-canvas);
}

.workspace-topbar p,
.workspace-topbar h1,
.workspace-topbar span,
.mod-summary {
  margin: 0;
}

.page-copy p {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--ui-muted);
  font-size: 0.82rem;
}

.page-copy p i {
  color: #4e4d54;
  font-style: normal;
}

.page-copy p strong {
  color: var(--ui-text);
  font-weight: 620;
}

.page-copy > span {
  display: block;
  margin-top: 2px;
  color: var(--ui-dim);
  font-size: 0.75rem;
}

.topbar-actions {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 7px;
}

button {
  min-height: 32px;
  padding: 0 11px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 5px;
  background: var(--ui-surface);
  color: var(--ui-muted);
  font: inherit;
  font-size: 0.78rem;
  font-weight: 580;
  cursor: pointer;
}

button:hover {
  border-color: #55545c;
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

button:disabled {
  color: var(--ui-dim);
  background: #18181a;
  cursor: not-allowed;
}

.icon-action {
  display: grid;
  width: 32px;
  padding: 0;
  place-items: center;
}

.workspace-status-strip {
  display: flex;
  min-width: 0;
  min-height: 31px;
  align-items: center;
  gap: 8px;
  padding: 0 20px;
  border-bottom: 1px solid var(--ui-border);
  color: var(--ui-muted);
  background: #151517;
  font-size: 0.73rem;
}

.workspace-status-strip strong {
  color: var(--ui-text-soft);
  font-weight: 590;
}

.workspace-status-strip i {
  color: #4b4a51;
  font-style: normal;
}

.status-dot {
  width: 7px;
  height: 7px;
  flex: none;
  border-radius: 50%;
  background: var(--ui-dim);
}

.status-dot.success {
  background: var(--ui-green);
  box-shadow: 0 0 0 3px var(--ui-green-soft);
}

.status-dot.warning {
  background: var(--ui-yellow);
  box-shadow: 0 0 0 3px var(--ui-yellow-soft);
}

.status-path {
  min-width: 0;
  overflow: hidden;
  color: var(--ui-dim);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.status-spacer {
  flex: 1;
}

.agent-action {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border-color: #665bc0;
  color: #f5f3ff;
  background: #5f54b8;
}

.agent-action:hover {
  border-color: #8174df;
  color: #ffffff;
  background: #6e62c9;
}

@media (max-width: 900px) {
  .workspace-topbar {
    gap: 12px;
  }

  .topbar-actions {
    flex-wrap: wrap;
  }
}

@media (max-width: 520px) {
  .workspace-topbar {
    padding: 7px 12px;
  }

  .workspace-status-strip {
    padding: 0 12px;
  }

  .status-path,
  .workspace-status-strip i {
    display: none;
  }
}
</style>
