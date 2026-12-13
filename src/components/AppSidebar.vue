<script setup lang="ts">
import { l } from "../i18n";
import UiIcon from "./UiIcon.vue";

export type WorkspaceView = "library" | "conflicts" | "appearance" | "agent" | "settings";

defineProps<{
  activeView: WorkspaceView;
  isImportModalOpen: boolean;
  conflictCount: number;
  modCount: number;
  enabledModCount: number;
  isLaunchingGame: boolean;
}>();

defineEmits<{
  select: [view: WorkspaceView];
  openImport: [];
  launchGame: [];
}>();
</script>

<template>
  <aside class="app-sidebar">
    <div class="brand">
      <span class="brand-mark" aria-hidden="true"><UiIcon name="layers" /></span>
      <div>
        <strong>Acumod</strong>
        <span>MOD Manager</span>
      </div>
    </div>

    <button
      type="button"
      class="import-shortcut"
      :class="{ active: isImportModalOpen }"
      @click="$emit('openImport')"
    >
      <span><UiIcon name="plus" />{{ l("导入 MOD", "Import MOD") }}</span>
    </button>

    <nav class="workspace-nav" :aria-label="l('主导航', 'Main navigation')">
      <p>{{ l("工作区", "Workspace") }}</p>
      <button
        type="button"
        :class="{ active: activeView === 'library' }"
        @click="$emit('select', 'library')"
      >
        <span><UiIcon name="library" />{{ l("MOD 库", "MOD Library") }}</span>
      </button>
      <button
        type="button"
        class="conflict-link"
        :class="{ active: activeView === 'conflicts' }"
        @click="$emit('select', 'conflicts')"
      >
        <span><UiIcon name="layers" />{{ l("冲突管理", "Conflicts") }}</span>
        <strong v-if="conflictCount">{{ conflictCount }}</strong>
      </button>
      <button
        type="button"
        :class="{ active: activeView === 'appearance' }"
        @click="$emit('select', 'appearance')"
      >
        <span><UiIcon name="gallery" />{{ l("外观预览", "Appearance") }}</span>
      </button>
      <button
        type="button"
        :class="{ active: activeView === 'agent' }"
        @click="$emit('select', 'agent')"
      >
        <span><UiIcon name="sparkles" />AcuAI</span>
      </button>

      <p class="tools-label">{{ l("工具", "Tools") }}</p>
      <button
        type="button"
        :class="{ active: activeView === 'settings' }"
        @click="$emit('select', 'settings')"
      >
        <span><UiIcon name="settings" />{{ l("设置", "Settings") }}</span>
      </button>
    </nav>

    <div class="sidebar-launch">
      <div class="sidebar-mod-stats" :aria-label="l('MOD 数量统计', 'MOD counts')">
        <div class="sidebar-stat-item">
          <span>{{ l("已安装", "Installed") }}</span>
          <strong>{{ modCount }}</strong>
        </div>
        <div class="sidebar-stat-item enabled">
          <span>{{ l("已启用", "Enabled") }}</span>
          <strong>{{ enabledModCount }}</strong>
        </div>
      </div>

      <button
        type="button"
        class="launch-game-button"
        :disabled="isLaunchingGame"
        :title="l('通过 Steam 启动怪物猎人：世界', 'Launch Monster Hunter: World via Steam')"
        @click="$emit('launchGame')"
      >
        <UiIcon name="play" />
        <span>{{ isLaunchingGame ? l("正在启动...", "Launching...") : l("开始游戏", "Launch Game") }}</span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.app-sidebar {
  display: flex;
  min-height: 0;
  height: 100%;
  flex-direction: column;
  padding: 14px 12px 12px;
  border-right: 1px solid var(--ui-border);
  background: var(--ui-sidebar);
}

.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  height: 40px;
  padding: 0 7px;
}

.brand-mark {
  display: grid;
  width: 29px;
  height: 29px;
  place-items: center;
  border: 1px solid #45444c;
  border-radius: 6px;
  color: #dedbe8;
  background: linear-gradient(145deg, #303035, #1d1d20);
  font-weight: 800;
}

.brand div {
  display: grid;
  gap: 1px;
}

.brand strong {
  color: var(--ui-text);
  font-size: 1.04rem;
  font-weight: 640;
}

.brand span:last-child {
  color: var(--ui-dim);
  font-size: 0.76rem;
}

.import-shortcut {
  display: flex;
  width: 100%;
  min-height: 38px;
  align-items: center;
  justify-content: space-between;
  margin-top: 16px;
  padding: 0 9px;
  border: 1px solid #403e49;
  border-radius: var(--ui-radius);
  color: #e6e4eb;
  background: #29282f;
  font: inherit;
  font-size: 1rem;
  cursor: pointer;
}

.import-shortcut > span,
.workspace-nav button > span {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 9px;
}

.import-shortcut:hover,
.import-shortcut.active {
  border-color: #57526e;
  color: #ffffff;
  background: #34313f;
}

kbd {
  padding: 1px 5px;
  border: 1px solid #4b4a51;
  border-radius: 4px;
  color: var(--ui-dim);
  background: #222225;
  font: inherit;
  font-size: 0.65rem;
}

.workspace-nav {
  display: grid;
  gap: 2px;
  margin-top: 16px;
}

.workspace-nav > p {
  margin: 0 0 5px;
  padding: 0 9px;
  color: var(--ui-dim);
  font-size: 0.78rem;
  font-weight: 700;
  letter-spacing: 0.05em;
  text-transform: uppercase;
}

.workspace-nav > p.tools-label {
  margin-top: 12px;
}

.workspace-nav button {
  display: flex;
  min-height: 34px;
  align-items: center;
  justify-content: space-between;
  padding: 0 9px;
  border: 1px solid transparent;
  border-radius: 5px;
  color: #aaa9b0;
  background: transparent;
  font: inherit;
  font-size: 1rem;
  font-weight: 540;
  text-align: left;
  cursor: pointer;
}

.workspace-nav button:hover {
  color: #e4e3e8;
  background: #202023;
}

.workspace-nav button.active {
  border-color: rgba(255, 255, 255, 0.025);
  color: #f1f0f4;
  background: #2a292e;
}

.workspace-nav button :deep(.ui-icon) {
  color: #77767f;
}

.workspace-nav button.active :deep(.ui-icon) {
  color: #b9b2ef;
}

.workspace-nav .conflict-link strong {
  display: inline-flex;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 9px;
  color: #d8d2ff;
  background: var(--ui-accent-soft);
  font-size: 0.72rem;
  line-height: 1;
  text-align: center;
}

.sidebar-launch {
  display: grid;
  gap: 8px;
  margin-top: auto;
  padding-top: 12px;
  border-top: 1px solid var(--ui-border);
}

.sidebar-mod-stats {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
}

.sidebar-stat-item {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 4px;
  padding: 6px 8px;
  border: 1px solid var(--ui-border);
  border-radius: var(--ui-radius);
  background: var(--ui-surface);
}

.sidebar-stat-item span {
  color: var(--ui-muted);
  font-size: 0.72rem;
  font-weight: 600;
}

.sidebar-stat-item strong {
  color: var(--ui-text);
  font-size: 0.84rem;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.sidebar-stat-item.enabled strong {
  color: var(--ui-accent);
}

.launch-game-button {
  display: flex;
  width: 100%;
  min-height: 38px;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 0 12px;
  border: 1px solid var(--ui-accent);
  border-radius: var(--ui-radius);
  color: #ffffff;
  background: var(--ui-accent);
  font: inherit;
  font-size: 0.9rem;
  font-weight: 700;
  cursor: pointer;
  transition: background 140ms ease, border-color 140ms ease;
}

.launch-game-button :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.launch-game-button:hover:not(:disabled) {
  border-color: var(--ui-accent-hover);
  background: var(--ui-accent-hover);
}

.launch-game-button:disabled {
  cursor: wait;
  opacity: 0.72;
}

@media (max-width: 760px) {
  .app-sidebar {
    min-height: 0;
    gap: 16px;
    padding: 8px 10px;
    border-right: 0;
    border-bottom: 1px solid var(--ui-border);
  }

  .workspace-nav {
    display: flex;
    min-width: 0;
    gap: 6px;
    margin: 0;
    overflow-x: auto;
  }

  .workspace-nav > p,
  .sidebar-launch,
  .import-shortcut kbd,
  .brand > div {
    display: none;
  }

  .import-shortcut {
    width: auto;
    margin: 0 0 0 auto;
  }

  .workspace-nav button {
    flex: 0 0 auto;
  }
}
</style>
