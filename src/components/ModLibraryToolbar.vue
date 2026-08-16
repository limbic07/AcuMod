<script setup lang="ts">
import { computed, ref } from "vue";
import UiIcon from "./UiIcon.vue";

interface CategoryFilterOption {
  id: string;
  label: string;
}

const props = defineProps<{
  isCategoryAction: boolean;
  isOrderAction: boolean;
  searchQuery: string;
  categoryFilter: string;
  statusFilter: string;
  conflictFilter: string;
  sort: "manual" | "installation" | "name" | "category" | "replacement";
  sortDirection: "asc" | "desc";
  prioritizeBranchGroups: boolean;
  categories: CategoryFilterOption[];
}>();

const emit = defineEmits<{
  manageCategories: [];
  updateSearchQuery: [value: string];
  updateCategoryFilter: [value: string];
  updateStatusFilter: [value: string];
  updateConflictFilter: [value: string];
  updateSort: [value: "manual" | "installation" | "name" | "category" | "replacement"];
  updateSortDirection: [value: "asc" | "desc"];
  updatePrioritizeBranchGroups: [value: boolean];
  applySort: [];
  restoreImportOrder: [];
}>();

const expandedSection = ref<"filter" | "sort" | null>(null);

const sortOptions = [
  { value: "manual", label: "手动" },
  { value: "installation", label: "导入顺序" },
  { value: "name", label: "名称" },
  { value: "category", label: "分类" },
  { value: "replacement", label: "替换目标" },
] as const;

const filterSummary = computed(() => {
  const labels: string[] = [];
  if (props.categoryFilter !== "all") {
    labels.push(props.categories.find((category) => category.id === props.categoryFilter)?.label ?? "分类");
  }
  if (props.statusFilter !== "all") labels.push(props.statusFilter === "enabled" ? "已启用" : "未启用");
  if (props.conflictFilter !== "all") labels.push(props.conflictFilter === "conflict" ? "有冲突" : "无冲突");
  return labels.length ? labels.join(" · ") : "全部 MOD";
});

const sortSummary = computed(() => {
  const label = sortOptions.find((option) => option.value === props.sort)?.label ?? "手动";
  return props.sort === "manual" ? label : `${label} · ${props.sortDirection === "asc" ? "升序" : "降序"}`;
});

function updateSearchQuery(event: Event) {
  emit("updateSearchQuery", (event.target as HTMLInputElement).value);
}

function updateCategoryFilter(event: Event) {
  emit("updateCategoryFilter", (event.target as HTMLSelectElement).value);
}

function updateStatusFilter(event: Event) {
  emit("updateStatusFilter", (event.target as HTMLSelectElement).value);
}

function updateConflictFilter(event: Event) {
  emit("updateConflictFilter", (event.target as HTMLSelectElement).value);
}

function toggleSection(section: "filter" | "sort") {
  expandedSection.value = expandedSection.value === section ? null : section;
}

function toggleSortDirection() {
  emit("updateSortDirection", props.sortDirection === "asc" ? "desc" : "asc");
}
</script>

<template>
  <div class="mod-browser-controls" @keydown.esc="expandedSection = null">
    <!-- 关键词检索独立于条件筛选，始终可见，避免用户为了继续搜索反复展开筛选面板。 -->
    <label class="search-field toolbar-search-field">
      <UiIcon name="search" />
      <input
        :value="props.searchQuery"
        type="search"
        placeholder="搜索名称、备注或替换目标"
        @input="updateSearchQuery"
      />
    </label>

    <div class="toolbar-disclosure-row" aria-label="MOD 检索与浏览控制">
      <section class="toolbar-disclosure" :class="{ expanded: expandedSection === 'filter' }">
        <button
          type="button"
          class="toolbar-disclosure-trigger"
          :aria-expanded="expandedSection === 'filter'"
          aria-controls="mod-filter-panel"
          @click="toggleSection('filter')"
        >
          <UiIcon name="filter" />
          <span class="toolbar-disclosure-title">筛选</span>
          <span class="toolbar-disclosure-summary">{{ filterSummary }}</span>
          <UiIcon name="chevron" class="toolbar-disclosure-chevron" :class="{ expanded: expandedSection === 'filter' }" />
        </button>

        <div v-if="expandedSection === 'filter'" id="mod-filter-panel" class="toolbar-popover filter-popover">
          <div class="filter-grid">
            <label class="filter-select">
              <span>分类</span>
              <select :value="props.categoryFilter" @change="updateCategoryFilter">
                <option value="all">全部分类</option>
                <option v-for="category in props.categories" :key="category.id" :value="category.id">
                  {{ category.label }}
                </option>
              </select>
            </label>
            <label class="filter-select">
              <span>状态</span>
              <select :value="props.statusFilter" @change="updateStatusFilter">
                <option value="all">全部状态</option>
                <option value="enabled">已启用</option>
                <option value="disabled">未启用</option>
              </select>
            </label>
            <label class="filter-select">
              <span>冲突</span>
              <select :value="props.conflictFilter" @change="updateConflictFilter">
                <option value="all">全部冲突</option>
                <option value="conflict">存在冲突</option>
                <option value="normal">无冲突</option>
              </select>
            </label>
          </div>

          <button
            type="button"
            class="filter-manage-button"
            :disabled="props.isCategoryAction"
            @click="$emit('manageCategories')"
          >
            <UiIcon name="settings" />管理分类
          </button>
        </div>
      </section>

      <section class="toolbar-disclosure" :class="{ expanded: expandedSection === 'sort' }">
        <button
          type="button"
          class="toolbar-disclosure-trigger"
          :aria-expanded="expandedSection === 'sort'"
          aria-controls="mod-sort-panel"
          @click="toggleSection('sort')"
        >
          <UiIcon name="sort" />
          <span class="toolbar-disclosure-title">排序</span>
          <span class="toolbar-disclosure-summary">{{ sortSummary }}</span>
          <UiIcon name="chevron" class="toolbar-disclosure-chevron" :class="{ expanded: expandedSection === 'sort' }" />
        </button>

        <div v-if="expandedSection === 'sort'" id="mod-sort-panel" class="toolbar-popover sort-popover">
          <div class="sort-option-group" role="group" aria-label="浏览排序方式">
            <button
              v-for="option in sortOptions"
              :key="option.value"
              type="button"
              class="sort-option"
              :class="{ active: props.sort === option.value }"
              :aria-pressed="props.sort === option.value"
              @click="$emit('updateSort', option.value)"
            >
              {{ option.label }}
            </button>
          </div>

          <div class="sort-settings-row">
            <button
              type="button"
              class="sort-setting-button"
              :disabled="props.sort === 'manual'"
              :aria-label="props.sortDirection === 'asc' ? '当前升序，点击切换倒序' : '当前倒序，点击切换升序'"
              @click="toggleSortDirection"
            >
              <UiIcon :name="props.sortDirection === 'asc' ? 'arrowUp' : 'arrowDown'" />
              {{ props.sortDirection === 'asc' ? '升序' : '降序' }}
            </button>
            <button
              type="button"
              class="sort-setting-button"
              :class="{ active: props.prioritizeBranchGroups }"
              :aria-pressed="props.prioritizeBranchGroups"
              title="仅影响自动排序"
              @click="$emit('updatePrioritizeBranchGroups', !props.prioritizeBranchGroups)"
            >
              分支组优先
            </button>
          </div>

          <div class="sort-action-row">
            <button
              type="button"
              class="sort-command primary"
              :disabled="props.sort === 'manual' || props.isOrderAction"
              @click="$emit('applySort')"
            >
              应用排序
            </button>
            <button
              type="button"
              class="sort-command"
              :disabled="props.isOrderAction"
              @click="$emit('restoreImportOrder')"
            >
              恢复导入顺序
            </button>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.mod-browser-controls {
  position: relative;
  z-index: 10;
  margin-top: 4px;
  display: flex;
  gap: 16px;
  align-items: flex-start;
  justify-content: space-between;
}

.toolbar-disclosure-row {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  margin-left: auto;
}

.toolbar-search-field {
  width: min(420px, 42%);
  flex: 0 1 420px;
}

.toolbar-disclosure {
  position: relative;
}

.toolbar-disclosure-trigger {
  display: grid;
  min-width: 232px;
  height: 38px;
  grid-template-columns: 16px auto minmax(0, 1fr) 16px;
  gap: 8px;
  align-items: center;
  padding: 0 10px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 7px;
  color: var(--ui-text-soft);
  background: var(--ui-surface);
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.toolbar-disclosure-trigger:hover,
.toolbar-disclosure.expanded .toolbar-disclosure-trigger {
  border-color: #c5b5a8;
  background: #f9f5f0;
}

.toolbar-disclosure-title {
  font-size: 0.83rem;
  font-weight: 700;
}

.toolbar-disclosure-summary {
  overflow: hidden;
  color: var(--ui-muted);
  font-size: 0.77rem;
  text-align: right;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.toolbar-disclosure-chevron {
  transition: transform 140ms ease;
}

.toolbar-disclosure-chevron.expanded {
  transform: rotate(180deg);
}

.toolbar-popover {
  position: absolute;
  z-index: 20;
  top: calc(100% + 7px);
  left: 0;
  display: grid;
  gap: 10px;
  width: 470px;
  padding: 11px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 8px;
  background: var(--ui-surface);
  box-shadow: 0 14px 30px rgba(75, 62, 50, 0.13);
}

.search-field {
  display: flex;
  height: 36px;
  min-width: 0;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  color: var(--ui-muted);
  background: #ffffff;
}

.search-field input {
  width: auto;
  min-width: 0;
  min-height: 0;
  flex: 1;
  padding: 0;
  border: 0;
  outline: 0;
  color: var(--ui-text);
  background: transparent;
  font: inherit;
  font-size: 0.82rem;
}

.filter-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.filter-select {
  display: grid;
  height: 36px;
  grid-template-columns: auto minmax(0, 1fr);
  gap: 7px;
  align-items: center;
  padding: 0 9px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  color: var(--ui-muted);
  background: #ffffff;
}

.filter-select > span {
  font-size: 0.74rem;
  font-weight: 700;
}

.filter-select select {
  min-width: 0;
  padding: 0;
  border: 0;
  outline: 0;
  color: var(--ui-text-soft);
  background: transparent;
  font: inherit;
  font-size: 0.79rem;
}

.filter-manage-button {
  display: inline-flex;
  width: fit-content;
  min-height: 30px;
  gap: 6px;
  align-items: center;
  padding: 0 8px;
  border: 0;
  color: var(--ui-muted);
  background: transparent;
  font: inherit;
  font-size: 0.76rem;
  cursor: pointer;
}

.filter-manage-button:hover:not(:disabled) {
  color: var(--ui-text);
}

.sort-popover {
  width: 410px;
}

.sort-option-group,
.sort-settings-row,
.sort-action-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.sort-option,
.sort-setting-button,
.sort-command {
  min-height: 30px;
  padding: 0 9px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 5px;
  color: var(--ui-text-soft);
  background: #ffffff;
  font: inherit;
  font-size: 0.77rem;
  font-weight: 650;
  white-space: nowrap;
  cursor: pointer;
}

.sort-option:hover:not(:disabled),
.sort-setting-button:hover:not(:disabled),
.sort-command:hover:not(:disabled) {
  border-color: #c5b5a8;
  background: #f8f3ed;
}

.sort-option.active,
.sort-setting-button.active {
  border-color: rgba(217, 119, 87, 0.38);
  color: #87452f;
  background: #f7e8df;
}

.sort-setting-button {
  display: inline-flex;
  gap: 5px;
  align-items: center;
}

.sort-action-row {
  justify-content: flex-end;
  padding-top: 2px;
  border-top: 1px solid var(--ui-border);
}

.sort-command.primary:not(:disabled) {
  border-color: var(--ui-accent);
  color: #ffffff;
  background: var(--ui-accent);
}

.sort-command:disabled,
.sort-setting-button:disabled,
.filter-manage-button:disabled {
  color: var(--ui-dim);
  cursor: not-allowed;
  opacity: 0.65;
}

@media (max-width: 760px) {
  .mod-browser-controls {
    display: grid;
  }

  .toolbar-search-field {
    width: 100%;
  }

  .toolbar-disclosure-row {
    display: grid;
    grid-template-columns: 1fr;
  }

  .toolbar-disclosure-trigger {
    width: 100%;
  }

  .toolbar-popover {
    position: static;
    width: auto;
    margin-top: 7px;
  }

  .filter-grid {
    grid-template-columns: 1fr;
  }
}
</style>
