<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import type {
  BranchGroupSuggestion,
  BranchGroupSuggestionSelection,
} from "../domain/branchGroupSuggestions";
import { l } from "../i18n";

const props = defineProps<{
  isOpen: boolean;
  suggestions: BranchGroupSuggestion[];
  isBusy: boolean;
  error: string;
}>();

const emit = defineEmits<{
  close: [];
  confirm: [selections: BranchGroupSuggestionSelection[]];
}>();

const selectedSuggestionIds = ref(new Set<string>());
const groupNames = reactive<Record<string, string>>({});

const allSelected = computed(
  () =>
    props.suggestions.length > 0 &&
    selectedSuggestionIds.value.size === props.suggestions.length,
);
const someSelected = computed(
  () => selectedSuggestionIds.value.size > 0 && !allSelected.value,
);
const selectedCount = computed(() => selectedSuggestionIds.value.size);

watch(
  () => [props.isOpen, props.suggestions] as const,
  ([isOpen, suggestions]) => {
    if (!isOpen) {
      return;
    }
    selectedSuggestionIds.value = new Set();
    for (const key of Object.keys(groupNames)) {
      delete groupNames[key];
    }
    for (const suggestion of suggestions) {
      groupNames[suggestion.id] = suggestion.suggestedName;
    }
  },
  { immediate: true },
);

function toggleAll(event: Event) {
  selectedSuggestionIds.value = (event.target as HTMLInputElement).checked
    ? new Set(props.suggestions.map((suggestion) => suggestion.id))
    : new Set();
}

function toggleSuggestion(suggestionId: string, event: Event) {
  const next = new Set(selectedSuggestionIds.value);
  if ((event.target as HTMLInputElement).checked) {
    next.add(suggestionId);
  } else {
    next.delete(suggestionId);
  }
  selectedSuggestionIds.value = next;
}

function confirmSelections() {
  const selections = props.suggestions
    .filter((suggestion) => selectedSuggestionIds.value.has(suggestion.id))
    .map((suggestion) => ({
      suggestionId: suggestion.id,
      name: groupNames[suggestion.id]?.trim() || suggestion.suggestedName,
      modIds: suggestion.members.map((member) => member.modId),
    }));
  emit("confirm", selections);
}
</script>

<template>
  <div
    v-if="props.isOpen"
    class="suggestion-backdrop"
    role="presentation"
    @mousedown.self="!props.isBusy && $emit('close')"
  >
    <section
      class="suggestion-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="branch-suggestion-title"
      @keydown.esc.prevent="!props.isBusy && $emit('close')"
    >
      <header class="suggestion-heading">
        <div>
          <h2 id="branch-suggestion-title">{{ l("自动创建分支组", "Auto-Group Variants") }}</h2>
          <p>{{ l(`${props.suggestions.length} 组建议`, `${props.suggestions.length} suggestion(s)`) }}</p>
        </div>
        <button
          type="button"
          class="close-button"
          :disabled="props.isBusy"
          :aria-label="l('关闭', 'Close')"
          :title="l('关闭', 'Close')"
          @click="$emit('close')"
        >
          &times;
        </button>
      </header>

      <label v-if="props.suggestions.length" class="select-all-row">
        <input
          type="checkbox"
          :checked="allSelected"
          :indeterminate="someSelected"
          :disabled="props.isBusy"
          @change="toggleAll"
        />
        <span>{{ l("全选建议", "Select all suggestions") }}</span>
      </label>

      <div v-if="props.suggestions.length" class="suggestion-table-wrap">
        <table class="suggestion-table">
          <colgroup>
            <col class="selection-column" />
            <col class="name-column" />
            <col class="member-column" />
            <col class="evidence-column" />
          </colgroup>
          <thead>
            <tr>
              <th scope="col">{{ l("选择", "Select") }}</th>
              <th scope="col">{{ l("分支组名称", "Branch Group Name") }}</th>
              <th scope="col">{{ l("包含 MOD", "Included MODs") }}</th>
              <th scope="col">{{ l("识别依据", "Signals") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="suggestion in props.suggestions" :key="suggestion.id">
              <td class="suggestion-selection">
                <input
                  type="checkbox"
                  :checked="selectedSuggestionIds.has(suggestion.id)"
                  :disabled="props.isBusy"
                  :aria-label="l(`选择 ${suggestion.suggestedName}`, `Select ${suggestion.suggestedName}`)"
                  @change="toggleSuggestion(suggestion.id, $event)"
                />
              </td>
              <td>
                <input
                  v-model="groupNames[suggestion.id]"
                  class="group-name-input"
                  maxlength="120"
                  :disabled="props.isBusy"
                  :aria-label="l('分支组名称', 'Branch group name')"
                />
              </td>
              <td>
                <ul class="member-list">
                  <li v-for="member in suggestion.members" :key="member.modId">
                    <strong>{{ member.name }}</strong>
                    <span>
                      {{ member.enabled ? l("已启用", "Enabled") : l("未启用", "Disabled") }} ·
                      {{ l(`${member.fileCount} 个文件`, `${member.fileCount} files`) }}
                    </span>
                  </li>
                </ul>
              </td>
              <td>
                <div class="evidence-list">
                  <span>{{ l(`全部共同文件 ${suggestion.sharedFileCount}`, `Shared files: ${suggestion.sharedFileCount}`) }}</span>
                  <span>{{ l(`最低相似度 ${suggestion.similarityPercent}%`, `Min similarity: ${suggestion.similarityPercent}%`) }}</span>
                  <span v-if="suggestion.minimumNameSimilarityPercent">
                    {{ l(`名称相似 ${suggestion.minimumNameSimilarityPercent}%`, `Name similarity: ${suggestion.minimumNameSimilarityPercent}%`) }}
                  </span>
                  <span v-if="suggestion.sameImportSource">{{ l("相同导入来源", "Same import source") }}</span>
                  <span v-if="suggestion.conflictPairCount">{{ l(`冲突关系 ${suggestion.conflictPairCount}`, `Conflicts: ${suggestion.conflictPairCount}`) }}</span>
                  <span v-for="label in suggestion.sharedTargetLabels" :key="label">{{ label }}</span>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p v-else class="empty-state">{{ l("没有识别到可建议的分支组。", "No branch group suggestions found.") }}</p>
      <p v-if="props.error" class="error-message">{{ props.error }}</p>

      <footer class="dialog-actions">
        <span>{{ l(`已选择 ${selectedCount} 组`, `${selectedCount} selected`) }}</span>
        <button type="button" class="secondary-button" :disabled="props.isBusy" @click="$emit('close')">
          {{ l("取消", "Cancel") }}
        </button>
        <button
          type="button"
          class="primary-button"
          :disabled="!selectedCount || props.isBusy"
          @click="confirmSelections"
        >
          {{ props.isBusy ? l("创建中", "Creating...") : l(`创建 ${selectedCount} 组`, `Create ${selectedCount} Group(s)`) }}
        </button>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.suggestion-backdrop {
  position: fixed;
  z-index: 24;
  inset: 0;
  display: grid;
  padding: 24px;
  place-items: center;
  background: rgba(23, 33, 31, 0.4);
}

.suggestion-dialog {
  display: grid;
  width: min(1040px, 100%);
  max-height: calc(100vh - 48px);
  gap: 12px;
  padding: 20px;
  overflow-x: hidden;
  overflow-y: auto;
  border: 1px solid #d9e2df;
  border-radius: 8px;
  background: #ffffff;
  box-shadow: 0 20px 60px rgba(23, 33, 31, 0.2);
}

.suggestion-heading,
.dialog-actions {
  display: flex;
  gap: 12px;
  align-items: center;
}

.suggestion-heading {
  justify-content: space-between;
}

.suggestion-heading h2,
.suggestion-heading p {
  margin: 0;
}

.suggestion-heading h2 {
  color: #17211f;
  font-size: 1.2rem;
}

.suggestion-heading p,
.dialog-actions > span {
  margin-top: 3px;
  color: #61756f;
  font-size: 0.8rem;
  font-weight: 700;
}

.close-button {
  display: grid;
  width: 34px;
  height: 34px;
  padding: 0;
  place-items: center;
  border: 1px solid #cbd8d4;
  border-radius: 5px;
  color: #435650;
  background: #ffffff;
  font: inherit;
  font-size: 1.25rem;
  cursor: pointer;
}

.select-all-row {
  display: flex;
  min-height: 34px;
  gap: 8px;
  align-items: center;
  color: #435650;
  font-size: 0.82rem;
  font-weight: 700;
}

input[type="checkbox"] {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: #24745b;
}

.suggestion-table-wrap {
  min-height: 0;
  max-height: min(62vh, 620px);
  overflow: auto;
  border: 1px solid #dfe7e3;
  border-radius: 6px;
}

.suggestion-table {
  width: 100%;
  min-width: 820px;
  border-collapse: collapse;
  table-layout: fixed;
}

.selection-column {
  width: 58px;
}

.name-column {
  width: 24%;
}

.member-column {
  width: 42%;
}

.evidence-column {
  width: 25%;
}

.suggestion-table th,
.suggestion-table td {
  padding: 10px 12px;
  border-bottom: 1px solid #e7eeeb;
  color: #435650;
  font-size: 0.8rem;
  text-align: left;
  vertical-align: top;
}

.suggestion-table th {
  position: sticky;
  z-index: 1;
  top: 0;
  color: #61756f;
  background: #f7faf8;
  font-size: 0.74rem;
}

.suggestion-selection,
.suggestion-table th:first-child {
  text-align: center;
  vertical-align: middle;
}

.group-name-input {
  width: 100%;
  min-height: 34px;
  padding: 0 9px;
  border: 1px solid #b9cbc4;
  border-radius: 5px;
  color: #17211f;
  background: #ffffff;
  font: inherit;
}

.member-list {
  display: grid;
  gap: 7px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.member-list li {
  display: grid;
  gap: 2px;
}

.member-list strong {
  color: #24332f;
  overflow-wrap: anywhere;
}

.member-list span {
  color: #72837e;
  font-size: 0.72rem;
}

.evidence-list {
  display: flex;
  gap: 5px;
  flex-wrap: wrap;
}

.evidence-list span {
  padding: 3px 6px;
  border: 1px solid #c7dcd3;
  border-radius: 4px;
  color: #315e52;
  background: #f1f7f4;
  font-size: 0.7rem;
  font-weight: 700;
}

.empty-state {
  margin: 0;
  padding: 36px 12px;
  border: 1px dashed #cbd8d4;
  border-radius: 6px;
  color: #61756f;
  text-align: center;
}

.error-message {
  margin: 0;
  color: #b42318;
  font-size: 0.82rem;
}

.dialog-actions {
  justify-content: flex-end;
}

.dialog-actions > span {
  margin-right: auto;
}

.dialog-actions button {
  min-height: 34px;
  padding: 0 12px;
  border: 1px solid #1d6f55;
  border-radius: 5px;
  font: inherit;
  font-weight: 700;
  cursor: pointer;
}

.dialog-actions .secondary-button {
  border-color: #cbd8d4;
  color: #24745b;
  background: #ffffff;
}

.dialog-actions .primary-button {
  color: #ffffff;
  background: #24745b;
}

button:disabled,
input:disabled {
  color: #72837e;
  background: #e8eeec;
  cursor: not-allowed;
}

.suggestion-backdrop {
  z-index: 80;
  background: rgba(5, 5, 7, 0.74);
  backdrop-filter: blur(2px);
}

.suggestion-dialog {
  max-width: calc(100vw - 40px);
  border-color: var(--ui-border-strong);
  color: var(--ui-text-soft);
  background: var(--ui-surface);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.45);
}

.suggestion-heading h2,
.suggestion-table strong {
  color: var(--ui-text);
}

.suggestion-heading p,
.select-all-row,
.member-list span,
.empty-state {
  color: var(--ui-muted);
}

.close-button,
.secondary-button,
.dialog-actions .secondary-button {
  border-color: var(--ui-border-strong);
  color: var(--ui-text-soft);
  background: var(--ui-surface);
}

.dialog-actions .primary-button {
  border-color: #665bc0;
  color: #f5f3ff;
  background: #5f54b8;
}

.suggestion-table-wrap,
.suggestion-table th,
.suggestion-table td {
  border-color: var(--ui-border);
}

.suggestion-table {
  color: var(--ui-text-soft);
  background: #171719;
}

.suggestion-table th {
  color: var(--ui-dim);
  background: #141416;
}

.suggestion-table tbody tr:hover {
  background: var(--ui-accent-soft);
}

.group-name-input {
  border-color: var(--ui-border-strong);
  color: var(--ui-text);
  background: #171719;
}

.evidence-list span {
  border-color: rgba(136, 120, 242, 0.3);
  color: #c9c2ff;
  background: var(--ui-accent-soft);
}

.empty-state {
  border-color: var(--ui-border-strong);
}

.error-message {
  color: #ee918c;
}

button:disabled,
input:disabled {
  border-color: var(--ui-border);
  color: #5f5e66;
  background: #19191b;
}

@media (max-width: 760px) {
  .suggestion-backdrop {
    padding: 12px;
  }

  .suggestion-dialog {
    max-height: calc(100vh - 24px);
    padding: 14px;
  }
}
</style>
