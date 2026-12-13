<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { l } from "../i18n";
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
}>();

const expandedSection = ref<"filter" | "sort" | null>(null);
const isSearchOpen = ref(false);
const searchInputRef = ref<HTMLInputElement | null>(null);

const isSearchExpanded = computed(() => isSearchOpen.value || Boolean(props.searchQuery.trim()));

const sortOptions = computed(
  () =>
    [
      { value: "manual", label: l("手动", "Manual") },
      { value: "installation", label: l("导入顺序", "Import Order") },
      { value: "name", label: l("名称", "Name") },
      { value: "category", label: l("分类", "Category") },
      { value: "replacement", label: l("替换目标", "Target") },
    ] as const,
);

const hasActiveFilter = computed(
  () =>
    props.categoryFilter !== "all" ||
    props.statusFilter !== "all" ||
    props.conflictFilter !== "all",
);

const filterSummary = computed(() => {
  const labels: string[] = [];
  if (props.categoryFilter !== "all") {
    labels.push(
      props.categories.find((category) => category.id === props.categoryFilter)?.label ??
        l("分类", "Category"),
    );
  }
  if (props.statusFilter !== "all") {
    labels.push(
      props.statusFilter === "enabled" ? l("已启用", "Enabled") : l("未启用", "Disabled"),
    );
  }
  if (props.conflictFilter !== "all") {
    labels.push(
      props.conflictFilter === "conflict" ? l("有冲突", "Conflicting") : l("无冲突", "No Conflicts"),
    );
  }
  return labels.length ? labels.join(" · ") : l("全部 MOD", "All MODs");
});

const sortSummary = computed(() => {
  const label = sortOptions.value.find((option) => option.value === props.sort)?.label ?? l("手动", "Manual");
  return props.sort === "manual"
    ? label
    : `${label} · ${props.sortDirection === "asc" ? l("升序", "Asc") : l("降序", "Desc")}`;
});

function openSearch() {
  expandedSection.value = null;
  isSearchOpen.value = true;
  void nextTick(() => {
    searchInputRef.value?.focus();
  });
}

function handleSearchBlur() {
  if (!props.searchQuery.trim()) {
    isSearchOpen.value = false;
  }
}

function handleSearchEsc() {
  if (props.searchQuery) {
    emit("updateSearchQuery", "");
  }
  isSearchOpen.value = false;
  searchInputRef.value?.blur();
}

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
    <!-- 搜索图标：点击后平滑渐变为长条搜索框；失焦且无内容时收起为图标。 -->
    <div
      class="expandable-search"
      :class="{ expanded: isSearchExpanded }"
      @click="!isSearchExpanded && openSearch()"
    >
      <button
        type="button"
        class="search-trigger"
        :title="l('搜索 MOD（名称、备注或替换目标）', 'Search MODs (name, note, or target)')"
        :aria-label="l('搜索 MOD', 'Search MODs')"
        @click.stop="openSearch"
      >
        <UiIcon name="search" />
      </button>
      <input
        ref="searchInputRef"
        :value="props.searchQuery"
        type="search"
        :tabindex="isSearchExpanded ? 0 : -1"
        :placeholder="l('搜索名称、备注或替换目标', 'Search name, note, or target')"
        @input="updateSearchQuery"
        @blur="handleSearchBlur"
        @keydown.esc.stop="handleSearchEsc"
      />
    </div>

    <div class="toolbar-disclosure-row" :aria-label="l('MOD 筛选与排序', 'Filter & sort MODs')">
      <section class="toolbar-disclosure" :class="{ expanded: expandedSection === 'filter' }">
        <button
          type="button"
          class="toolbar-icon-trigger"
          :class="{ 'has-active': hasActiveFilter, active: expandedSection === 'filter' }"
          :title="l(`筛选：${filterSummary}`, `Filter: ${filterSummary}`)"
          :aria-label="l(`筛选：${filterSummary}`, `Filter: ${filterSummary}`)"
          :aria-expanded="expandedSection === 'filter'"
          aria-controls="mod-filter-panel"
          @click="toggleSection('filter')"
        >
          <UiIcon name="filter" />
          <span v-if="hasActiveFilter" class="active-dot" aria-hidden="true"></span>
        </button>

        <div v-if="expandedSection === 'filter'" id="mod-filter-panel" class="toolbar-popover filter-popover">
          <div class="filter-grid">
            <label class="filter-select">
              <span>{{ l("分类", "Category") }}</span>
              <select :value="props.categoryFilter" @change="updateCategoryFilter">
                <option value="all">{{ l("全部分类", "All categories") }}</option>
                <option v-for="category in props.categories" :key="category.id" :value="category.id">
                  {{ category.label }}
                </option>
              </select>
            </label>
            <label class="filter-select">
              <span>{{ l("状态", "Status") }}</span>
              <select :value="props.statusFilter" @change="updateStatusFilter">
                <option value="all">{{ l("全部状态", "All statuses") }}</option>
                <option value="enabled">{{ l("已启用", "Enabled") }}</option>
                <option value="disabled">{{ l("未启用", "Disabled") }}</option>
              </select>
            </label>
            <label class="filter-select">
              <span>{{ l("冲突", "Conflicts") }}</span>
              <select :value="props.conflictFilter" @change="updateConflictFilter">
                <option value="all">{{ l("全部冲突", "All") }}</option>
                <option value="conflict">{{ l("存在冲突", "Conflicting") }}</option>
                <option value="normal">{{ l("无冲突", "No conflicts") }}</option>
              </select>
            </label>
          </div>

          <button
            type="button"
            class="filter-manage-button"
            :disabled="props.isCategoryAction"
            @click="$emit('manageCategories')"
          >
            <UiIcon name="settings" />{{ l("管理分类", "Manage Categories") }}
          </button>
        </div>
      </section>

      <section class="toolbar-disclosure" :class="{ expanded: expandedSection === 'sort' }">
        <button
          type="button"
          class="toolbar-icon-trigger"
          :class="{ active: expandedSection === 'sort' }"
          :title="l(`排序：${sortSummary}`, `Sort: ${sortSummary}`)"
          :aria-label="l(`排序：${sortSummary}`, `Sort: ${sortSummary}`)"
          :aria-expanded="expandedSection === 'sort'"
          aria-controls="mod-sort-panel"
          @click="toggleSection('sort')"
        >
          <UiIcon name="sort" />
        </button>

        <div v-if="expandedSection === 'sort'" id="mod-sort-panel" class="toolbar-popover sort-popover">
          <div class="sort-option-group" role="group" :aria-label="l('浏览排序方式', 'Sort mode')">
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
              :aria-label="props.sortDirection === 'asc' ? l('当前升序，点击切换倒序', 'Ascending — click to switch to descending') : l('当前倒序，点击切换升序', 'Descending — click to switch to ascending')"
              @click="toggleSortDirection"
            >
              <UiIcon :name="props.sortDirection === 'asc' ? 'arrowUp' : 'arrowDown'" />
              {{ props.sortDirection === 'asc' ? l("升序", "Asc") : l("降序", "Desc") }}
            </button>
            <button
              type="button"
              class="sort-setting-button"
              :class="{ active: props.prioritizeBranchGroups }"
              :aria-pressed="props.prioritizeBranchGroups"
              :title="l('仅影响自动排序', 'Affects auto-sorting only')"
              @click="$emit('updatePrioritizeBranchGroups', !props.prioritizeBranchGroups)"
            >
              {{ l("分支组优先", "Groups First") }}
            </button>
          </div>

          <div class="sort-action-row">
            <button
              type="button"
              class="sort-command primary"
              :disabled="props.sort === 'manual' || props.isOrderAction"
              @click="$emit('applySort')"
            >
              {{ l("应用当前排序到手动排序", "Apply Sort to Manual Order") }}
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
  z-index: 25;
  display: flex;
  gap: 6px;
  align-items: center;
}

.expandable-search {
  display: flex;
  width: 32px;
  height: 32px;
  align-items: center;
  overflow: hidden;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  background: var(--ui-surface);
  cursor: pointer;
  transition: width 220ms cubic-bezier(0.22, 1, 0.36, 1), border-color 140ms ease,
    background 140ms ease, box-shadow 140ms ease;
}

.expandable-search:hover {
  border-color: #c5b5a8;
  background: #f9f5f0;
}

.expandable-search.expanded {
  width: 232px;
  border-color: var(--ui-accent);
  background: #ffffff;
  cursor: text;
  box-shadow: 0 0 0 2px rgba(217, 119, 87, 0.14);
}

.search-trigger {
  display: grid;
  width: 30px;
  height: 30px;
  min-height: 0;
  flex: none;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 0;
  color: var(--ui-muted);
  background: transparent;
  cursor: pointer;
}

.expandable-search:hover .search-trigger,
.expandable-search.expanded .search-trigger {
  color: var(--ui-text);
}

.expandable-search input {
  width: 0;
  min-width: 0;
  min-height: 0;
  flex: 1 1 auto;
  padding: 0;
  border: 0;
  outline: 0;
  opacity: 0;
  color: var(--ui-text);
  background: transparent;
  font: inherit;
  font-size: 0.78rem;
  transition: opacity 160ms ease, padding 160ms ease;
}

.expandable-search.expanded input {
  width: auto;
  padding-right: 8px;
  opacity: 1;
}

.toolbar-disclosure-row {
  display: flex;
  gap: 6px;
  align-items: center;
}

.toolbar-disclosure {
  position: relative;
}

.toolbar-icon-trigger {
  position: relative;
  display: grid;
  width: 32px;
  height: 32px;
  min-height: 32px;
  padding: 0;
  place-items: center;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  color: var(--ui-muted);
  background: var(--ui-surface);
  cursor: pointer;
  transition: border-color 140ms ease, background 140ms ease, color 140ms ease;
}

.toolbar-icon-trigger:hover,
.toolbar-icon-trigger.active,
.toolbar-icon-trigger.has-active {
  border-color: #c5b5a8;
  color: var(--ui-text);
  background: #f9f5f0;
}

.active-dot {
  position: absolute;
  top: 5px;
  right: 5px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--ui-accent);
}

.toolbar-popover {
  position: absolute;
  z-index: 40;
  top: calc(100% + 7px);
  right: 0;
  left: auto;
  display: grid;
  gap: 10px;
  width: 450px;
  max-width: calc(100vw - 28px);
  padding: 11px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 8px;
  background: var(--ui-surface);
  box-shadow: 0 14px 30px rgba(75, 62, 50, 0.13);
}

.filter-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.filter-select {
  display: grid;
  height: 34px;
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
  .expandable-search.expanded {
    width: 170px;
  }

  .filter-grid {
    grid-template-columns: 1fr;
  }
}
</style>
