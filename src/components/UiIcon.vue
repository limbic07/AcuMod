<script setup lang="ts">
defineProps<{
  name:
    | "library"
    | "import"
    | "layers"
    | "settings"
    | "refresh"
    | "sparkles"
    | "search"
    | "plus"
    | "chevron"
    | "sort"
    | "folder"
    | "trash"
    | "edit"
    | "close"
    | "power"
    | "loader"
    | "swap"
    | "arrowUp"
    | "arrowDown"
    | "arrowToTop"
    | "filter"
    | "grip"
    | "play"
    | "camera"
    | "grid"
    | "list"
    | "gallery";
}>();
</script>

<template>
  <svg class="ui-icon" viewBox="0 0 24 24" aria-hidden="true">
    <template v-if="name === 'library'">
      <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20" />
      <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2Z" />
      <path d="M8 7h8M8 11h6" />
    </template>
    <template v-else-if="name === 'import'">
      <path d="m7.5 4.3 4.5-2.1 4.5 2.1M4 7l8 4 8-4M4 7v10l8 4 8-4V7" />
      <path d="M12 11v7m-3-3 3 3 3-3" />
    </template>
    <template v-else-if="name === 'layers'">
      <path d="m12 3 8 4-8 4-8-4 8-4Z" />
      <path d="m4 12 8 4 8-4M4 17l8 4 8-4" />
    </template>
    <template v-else-if="name === 'settings'">
      <path d="M4 6h10M18 6h2M4 12h2M10 12h10M4 18h7M15 18h5" />
      <circle cx="16" cy="6" r="2" />
      <circle cx="8" cy="12" r="2" />
      <circle cx="13" cy="18" r="2" />
    </template>
    <template v-else-if="name === 'refresh'">
      <path d="M20 7v5h-5M4 17v-5h5" />
      <path d="M6.1 8A7 7 0 0 1 18.8 9M17.9 16A7 7 0 0 1 5.2 15" />
    </template>
    <template v-else-if="name === 'sparkles'">
      <path d="m12 3 1.3 3.7L17 8l-3.7 1.3L12 13l-1.3-3.7L7 8l3.7-1.3L12 3Z" />
      <path d="m18 14 .8 2.2L21 17l-2.2.8L18 20l-.8-2.2L15 17l2.2-.8L18 14ZM5 12l.7 1.8 1.8.7-1.8.7L5 17l-.7-1.8-1.8-.7 1.8-.7L5 12Z" />
    </template>
    <template v-else-if="name === 'search'">
      <circle cx="11" cy="11" r="6" />
      <path d="m16 16 4 4" />
    </template>
    <template v-else-if="name === 'plus'">
      <path d="M12 5v14M5 12h14" />
    </template>
    <template v-else-if="name === 'chevron'">
      <path d="m8 10 4 4 4-4" />
    </template>
    <template v-else-if="name === 'sort'">
      <path d="M10 6h10M10 12h7M10 18h4M4 4v16m-3-3 3 3 3-3" />
    </template>
    <template v-else-if="name === 'folder'">
      <path d="M3 6h7l2 2h9v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    </template>
    <template v-else-if="name === 'trash'">
      <path d="M3 6h18M8 6V4h8v2M19 6l-1 15H6L5 6M10 11v6M14 11v6" />
    </template>
    <template v-else-if="name === 'edit'">
      <path d="M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z" />
    </template>
    <template v-else-if="name === 'close'">
      <path d="M6 6l12 12M18 6 6 18" />
    </template>
    <template v-else-if="name === 'power'">
      <path d="M12 2v10M18.4 6.6a8 8 0 1 1-12.8 0" />
    </template>
    <template v-else-if="name === 'loader'">
      <path d="M21 12a9 9 0 1 1-6.2-8.6" />
    </template>
    <template v-else-if="name === 'swap'">
      <path d="M7 7h11l-3-3M17 17H6l3 3M18 7l-3 3M6 17l3-3" />
    </template>
    <template v-else-if="name === 'arrowUp'">
      <path d="m6 15 6-6 6 6" />
    </template>
    <template v-else-if="name === 'arrowDown'">
      <path d="m6 9 6 6 6-6" />
    </template>
    <template v-else-if="name === 'filter'">
      <path d="M4 5h16l-6 7v5l-4 2v-7Z" />
    </template>
    <template v-else-if="name === 'grip'">
      <circle cx="9" cy="6" r=".7" fill="currentColor" stroke="none" />
      <circle cx="15" cy="6" r=".7" fill="currentColor" stroke="none" />
      <circle cx="9" cy="12" r=".7" fill="currentColor" stroke="none" />
      <circle cx="15" cy="12" r=".7" fill="currentColor" stroke="none" />
      <circle cx="9" cy="18" r=".7" fill="currentColor" stroke="none" />
      <circle cx="15" cy="18" r=".7" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'play'">
      <polygon points="6 4 20 12 6 20 6 4" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'camera'">
      <path d="M4 8a2 2 0 0 1 2-2h2.2l1.3-2h5l1.3 2H18a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8Z" />
      <circle cx="12" cy="13" r="3.5" />
    </template>
    <template v-else-if="name === 'grid'">
      <rect x="3.5" y="3.5" width="7" height="7" rx="1.2" />
      <rect x="13.5" y="3.5" width="7" height="7" rx="1.2" />
      <rect x="3.5" y="13.5" width="7" height="7" rx="1.2" />
      <rect x="13.5" y="13.5" width="7" height="7" rx="1.2" />
    </template>
    <template v-else-if="name === 'list'">
      <path d="M8 6h12M8 12h12M8 18h12" />
      <circle cx="4.5" cy="6" r="1" fill="currentColor" stroke="none" />
      <circle cx="4.5" cy="12" r="1" fill="currentColor" stroke="none" />
      <circle cx="4.5" cy="18" r="1" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'gallery'">
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <circle cx="8.5" cy="9.5" r="1.5" />
      <path d="m21 15-4.5-4.5L7 20" />
    </template>
    <template v-else-if="name === 'arrowToTop'">
      <path d="M5 5h14" />
      <path d="M12 19V9" />
      <path d="m7 14 5-5 5 5" />
    </template>
  </svg>
</template>

<style scoped>
.ui-icon {
  width: 16px;
  height: 16px;
  flex: 0 0 auto;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.75;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
