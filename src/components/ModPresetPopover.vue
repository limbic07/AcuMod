<script setup lang="ts">
import { computed, ref } from "vue";
import type { ModPreset } from "../api/modLibrary";
import { l, localizeCategoryName } from "../i18n";
import UiIcon from "./UiIcon.vue";

const props = defineProps<{
  presets: ModPreset[];
  currentEnabledModIds: string[];
  isBusy: boolean;
  error: string;
}>();

const emit = defineEmits<{
  create: [payload: { name: string; includeModelRemaps: boolean }];
  apply: [preset: ModPreset];
  overwrite: [preset: ModPreset];
  rename: [payload: { presetId: string; name: string }];
  toggleIncludeRemaps: [payload: { presetId: string; includeModelRemaps: boolean }];
  delete: [preset: ModPreset];
}>();

const isOpen = ref(false);
const newPresetName = ref("");
const newIncludeRemaps = ref(false);
const renamingPresetId = ref("");
const renamingDraft = ref("");

const activePreset = computed(
  () => props.presets.find((preset) => preset.isActive) ?? props.presets[0] ?? null,
);

const currentEnabledKey = computed(() => [...props.currentEnabledModIds].sort().join("\0"));

function isCurrentMatch(preset: ModPreset): boolean {
  return [...preset.enabledModIds].sort().join("\0") === currentEnabledKey.value;
}

function remapCount(preset: ModPreset): number {
  return Object.keys(preset.modRemaps ?? {}).length;
}

function submitCreate() {
  const trimmed = newPresetName.value.trim();
  if (!trimmed || props.isBusy) {
    return;
  }
  emit("create", { name: trimmed, includeModelRemaps: newIncludeRemaps.value });
  newPresetName.value = "";
}

function startRename(preset: ModPreset) {
  renamingPresetId.value = preset.id;
  renamingDraft.value = preset.name;
}

function cancelRename() {
  renamingPresetId.value = "";
  renamingDraft.value = "";
}

function submitRename(presetId: string) {
  const trimmed = renamingDraft.value.trim();
  if (!trimmed || props.isBusy) {
    return;
  }
  emit("rename", { presetId, name: trimmed });
  cancelRename();
}

function handleApply(preset: ModPreset) {
  isOpen.value = false;
  emit("apply", preset);
}
</script>

<template>
  <section class="preset-disclosure" :class="{ expanded: isOpen }" @keydown.esc="isOpen = false">
    <div class="preset-trigger-group">
      <button
        type="button"
        class="preset-trigger"
        :class="{ active: isOpen }"
        :aria-expanded="isOpen"
        :title="l('切换或管理 MOD 预设', 'Switch or manage MOD presets')"
        @click="isOpen = !isOpen"
      >
        <UiIcon name="layers" />
        <span>{{ l("预设", "Presets") }}</span>
        <UiIcon name="chevron" class="preset-chevron" :class="{ expanded: isOpen }" />
      </button>
      <span
        v-if="activePreset"
        class="active-preset-label"
        :title="l(`当前预设：${activePreset.name}`, `Active preset: ${localizeCategoryName(activePreset.name)}`)"
      >
        {{ localizeCategoryName(activePreset.name) }}
      </span>
    </div>

    <div v-if="isOpen" class="preset-popover" role="region" :aria-label="l('MOD 预设管理', 'MOD Preset Manager')">
      <div class="preset-popover-header">
        <strong>{{ l("MOD 预设", "MOD Presets") }}</strong>
        <button type="button" class="close-popover" :aria-label="l('关闭预设面板', 'Close presets')" @click="isOpen = false">
          ×
        </button>
      </div>

      <form class="create-preset-form" @submit.prevent="submitCreate">
        <div class="create-preset-row">
          <input
            v-model="newPresetName"
            type="text"
            maxlength="60"
            :disabled="isBusy"
            :placeholder="l('新预设名称（如：联机纯净、太刀外观）', 'New preset name (e.g. Clean Co-op, LS Cosmetics)')"
          />
          <button type="submit" class="primary-cmd" :disabled="isBusy || !newPresetName.trim()">
            {{ l("保存当前", "Save Current") }}
          </button>
        </div>
        <label class="remap-toggle-row">
          <input v-model="newIncludeRemaps" type="checkbox" :disabled="isBusy" />
          <span>{{ l("模型改绑随预设变化（默认关闭）", "Include model remaps with preset (off by default)") }}</span>
        </label>
      </form>

      <p v-if="error" class="preset-error">{{ error }}</p>

      <ul v-if="presets.length" class="preset-list">
        <li v-for="preset in presets" :key="preset.id" class="preset-item">
          <template v-if="renamingPresetId === preset.id">
            <div class="rename-row">
              <input
                v-model="renamingDraft"
                type="text"
                maxlength="60"
                :disabled="isBusy"
                @keydown.enter.prevent="submitRename(preset.id)"
                @keydown.esc.stop="cancelRename"
              />
              <button type="button" class="primary-cmd" :disabled="isBusy || !renamingDraft.trim()" @click="submitRename(preset.id)">
                {{ l("确定", "Save") }}
              </button>
              <button type="button" class="subtle-cmd" :disabled="isBusy" @click="cancelRename">
                {{ l("取消", "Cancel") }}
              </button>
            </div>
          </template>
          <template v-else>
            <div class="preset-item-top">
              <div class="preset-meta">
                <strong>{{ localizeCategoryName(preset.name) }}</strong>
                <span v-if="preset.isActive" class="match-badge active">{{ l("使用中", "Active") }}</span>
                <span v-else-if="isCurrentMatch(preset)" class="match-badge">{{ l("已匹配", "Matched") }}</span>
                <small>{{ l(`${preset.enabledModIds.length} 个 MOD`, `${preset.enabledModIds.length} MODs`) }}</small>
              </div>
              <div class="preset-actions">
                <button
                  type="button"
                  class="primary-cmd"
                  :disabled="isBusy"
                  @click="handleApply(preset)"
                >
                  {{ l("应用", "Apply") }}
                </button>
                <button
                  type="button"
                  class="subtle-cmd"
                  :disabled="isBusy"
                  :title="l('用当前已启用 MOD 和改绑覆盖更新此预设', 'Overwrite this preset with currently enabled MODs and remaps')"
                  @click="$emit('overwrite', preset)"
                >
                  {{ l("覆盖", "Overwrite") }}
                </button>
                <button
                  type="button"
                  class="icon-cmd"
                  :disabled="isBusy"
                  :title="l('重命名预设', 'Rename preset')"
                  :aria-label="l('重命名预设', 'Rename preset')"
                  @click="startRename(preset)"
                >
                  <UiIcon name="edit" />
                </button>
                <button
                  type="button"
                  class="icon-cmd danger"
                  :disabled="isBusy || presets.length <= 1"
                  :title="presets.length <= 1 ? l('至少保留一个预设', 'Keep at least one preset') : l('删除预设', 'Delete preset')"
                  :aria-label="l('删除预设', 'Delete preset')"
                  @click="$emit('delete', preset)"
                >
                  <UiIcon name="trash" />
                </button>
              </div>
            </div>

            <label class="remap-toggle-row item-toggle">
              <input
                type="checkbox"
                :checked="preset.includeModelRemaps"
                :disabled="isBusy"
                @change="
                  $emit('toggleIncludeRemaps', {
                    presetId: preset.id,
                    includeModelRemaps: ($event.target as HTMLInputElement).checked,
                  })
                "
              />
              <span>
                {{ l("改绑跟随预设", "Sync model remaps") }}
                <small v-if="remapCount(preset)">{{ l(`（已存 ${remapCount(preset)} 个改绑）`, ` (${remapCount(preset)} saved)`) }}</small>
              </span>
            </label>
          </template>
        </li>
      </ul>
      <p v-else class="preset-empty">
        {{ l(`还没有保存过预设。输入名称即可将当前已启用的 ${currentEnabledModIds.length} 个 MOD 保存为预设。`, `No presets yet. Enter a name to save the ${currentEnabledModIds.length} currently enabled MODs as a preset.`) }}
      </p>
    </div>
  </section>
</template>

<style scoped>
.preset-disclosure {
  position: relative;
  z-index: 25;
}

.preset-trigger-group {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.preset-trigger {
  display: inline-flex;
  height: 30px;
  min-height: 30px;
  align-items: center;
  gap: 5px;
  padding: 0 9px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  color: var(--ui-text-soft);
  background: var(--ui-surface);
  font: inherit;
  font-size: 0.78rem;
  font-weight: 620;
  white-space: nowrap;
  cursor: pointer;
}

.preset-trigger :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.preset-chevron {
  transition: transform 140ms ease;
}

.preset-chevron.expanded {
  transform: rotate(180deg);
}

.preset-trigger:hover,
.preset-trigger.active {
  border-color: #c5b5a8;
  color: var(--ui-text);
  background: #f9f5f0;
}

.active-preset-label {
  max-width: 180px;
  overflow: hidden;
  padding: 3px 9px;
  border: 1px solid rgba(217, 119, 87, 0.34);
  border-radius: 999px;
  color: #87452f;
  background: #f7e8df;
  font-size: 0.76rem;
  font-weight: 680;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.preset-popover {
  position: absolute;
  z-index: 45;
  top: calc(100% + 7px);
  left: 0;
  right: auto;
  display: grid;
  gap: 10px;
  width: 420px;
  max-width: calc(100vw - 28px);
  max-height: min(560px, calc(100vh - 110px));
  overflow-y: auto;
  padding: 12px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 9px;
  color: var(--ui-text-soft);
  background: var(--ui-surface);
  box-shadow: 0 16px 36px rgba(75, 62, 50, 0.16);
}

.preset-popover-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.preset-popover-header strong {
  color: var(--ui-text);
  font-size: 0.88rem;
}

.close-popover {
  display: grid;
  width: 26px;
  height: 26px;
  min-height: 26px;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 5px;
  color: var(--ui-muted);
  background: transparent;
  font-size: 1.05rem;
  cursor: pointer;
}

.close-popover:hover {
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

.create-preset-form {
  display: grid;
  gap: 6px;
  padding-bottom: 10px;
  border-bottom: 1px solid var(--ui-border);
}

.create-preset-row,
.rename-row {
  display: flex;
  gap: 6px;
  align-items: center;
}

.create-preset-row input,
.rename-row input {
  min-width: 0;
  flex: 1 1 auto;
  height: 32px;
  min-height: 32px;
  padding: 0 9px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  color: var(--ui-text);
  background: #ffffff;
  font: inherit;
  font-size: 0.78rem;
}

.remap-toggle-row {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--ui-muted);
  font-size: 0.74rem;
  cursor: pointer;
  user-select: none;
}

.remap-toggle-row input {
  width: 14px;
  height: 14px;
  min-height: 0;
  margin: 0;
  accent-color: var(--ui-accent);
}

.remap-toggle-row small {
  color: var(--ui-dim);
  font-size: 0.72rem;
}

.preset-error {
  margin: 0;
  padding: 6px 8px;
  border: 1px solid rgba(186, 91, 81, 0.3);
  border-radius: 6px;
  color: var(--ui-red);
  background: var(--ui-red-soft);
  font-size: 0.76rem;
}

.preset-list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.preset-item {
  display: grid;
  gap: 6px;
  padding: 9px 10px;
  border: 1px solid var(--ui-border);
  border-radius: 7px;
  background: #fbfaf7;
}

.preset-item-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.preset-meta {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.preset-meta strong {
  color: var(--ui-text);
  font-size: 0.83rem;
  overflow-wrap: anywhere;
}

.preset-meta small {
  color: var(--ui-dim);
  font-size: 0.73rem;
}

.match-badge {
  padding: 1px 6px;
  border: 1px solid rgba(154, 101, 72, 0.3);
  border-radius: 999px;
  color: #7c4d35;
  background: rgba(154, 101, 72, 0.12);
  font-size: 0.68rem;
  font-weight: 700;
}

.preset-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 4px;
}

.primary-cmd,
.subtle-cmd,
.icon-cmd {
  height: 28px;
  min-height: 28px;
  padding: 0 9px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 5px;
  font: inherit;
  font-size: 0.74rem;
  font-weight: 620;
  white-space: nowrap;
  cursor: pointer;
}

.primary-cmd {
  border-color: var(--ui-accent);
  color: #ffffff;
  background: var(--ui-accent);
}

.primary-cmd:hover:not(:disabled) {
  border-color: var(--ui-accent-hover);
  background: var(--ui-accent-hover);
}

.subtle-cmd,
.icon-cmd {
  color: var(--ui-text-soft);
  background: #ffffff;
}

.subtle-cmd:hover:not(:disabled),
.icon-cmd:hover:not(:disabled) {
  border-color: #c5b5a8;
  color: var(--ui-text);
  background: #f5f1ea;
}

.icon-cmd {
  display: grid;
  width: 28px;
  padding: 0;
  place-items: center;
}

.icon-cmd :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.icon-cmd.danger {
  color: var(--ui-red);
}

.primary-cmd:disabled,
.subtle-cmd:disabled,
.icon-cmd:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.preset-empty {
  margin: 0;
  padding: 10px 4px;
  color: var(--ui-muted);
  font-size: 0.78rem;
  line-height: 1.5;
}
</style>
