<script setup lang="ts">
import { computed } from "vue";
import type { OperationProgress } from "../api/operations";
import { l, localizeBackendText } from "../i18n";

const props = defineProps<{
  operation: OperationProgress | null;
  defaultText: string;
  noticeText?: string;
  noticeKind?: "info" | "error";
}>();

defineEmits<{
  dismissNotice: [];
}>();

const hasKnownTotal = computed(
  () => props.operation?.total !== null && props.operation?.total !== undefined,
);

const completionPercent = computed(() => {
  if (!props.operation?.total || props.operation.total <= 0) {
    return 0;
  }

  return Math.min(100, Math.round((props.operation.completed / props.operation.total) * 100));
});

const elapsedLabel = computed(() => {
  const elapsedSeconds = Math.max(0, Math.floor((props.operation?.elapsedMillis ?? 0) / 1000));
  const minutes = Math.floor(elapsedSeconds / 60);
  const seconds = elapsedSeconds % 60;

  return minutes > 0
    ? l(`${minutes} 分 ${seconds} 秒`, `${minutes}m ${seconds}s`)
    : l(`${seconds} 秒`, `${seconds}s`);
});
</script>

<template>
  <!-- 固定高度单行状态栏：常态展示 MOD 安装/启用统计，执行任务或有实时结果时原地覆盖，避免界面跳动。 -->
  <section
    class="operation-status"
    :class="{
      'is-running': Boolean(operation),
      'is-error': !operation && Boolean(noticeText) && noticeKind === 'error',
      'is-notice': !operation && Boolean(noticeText) && noticeKind !== 'error',
    }"
    aria-live="polite"
  >
    <template v-if="operation">
      <div class="operation-copy">
        <span class="status-indicator running" aria-hidden="true"></span>
        <strong>{{ localizeBackendText(operation.title) }}</strong>
        <span>{{ localizeBackendText(operation.phase) }}</span>
        <small v-if="operation.currentItem" :title="operation.currentItem">
          {{ operation.currentItem }}
        </small>
      </div>

      <div class="operation-progress">
        <div v-if="hasKnownTotal" class="progress-track" aria-hidden="true">
          <span :style="{ width: `${completionPercent}%` }" />
        </div>
        <span v-if="hasKnownTotal" class="progress-count">
          {{ operation.completed }} / {{ operation.total }}
        </span>
        <span class="elapsed">{{ elapsedLabel }}</span>
      </div>
    </template>

    <template v-else-if="noticeText">
      <div class="operation-copy">
        <span
          class="status-indicator"
          :class="noticeKind === 'error' ? 'error' : 'info'"
          aria-hidden="true"
        ></span>
        <span class="notice-message" :title="localizeBackendText(noticeText)">{{ localizeBackendText(noticeText) }}</span>
      </div>

      <button
        type="button"
        class="dismiss-notice"
        :title="l('恢复默认统计显示', 'Restore default summary')"
        :aria-label="l('关闭提示', 'Dismiss notice')"
        @click="$emit('dismissNotice')"
      >
        ×
      </button>
    </template>

    <template v-else>
      <div class="operation-copy">
        <span class="default-summary">{{ defaultText }}</span>
      </div>
    </template>
  </section>
</template>

<style scoped>
.operation-status {
  display: flex;
  height: 32px;
  min-height: 32px;
  min-width: 0;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  padding: 0 18px;
  border-bottom: 1px solid var(--ui-border);
  background: #f4f2ec;
  transition: background 140ms ease;
}

.operation-status.is-running {
  background: #f6efe7;
}

.operation-status.is-notice {
  background: #f5efe7;
}

.operation-status.is-error {
  background: #fbf0ee;
}

.operation-copy,
.operation-progress {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
}

.status-indicator {
  width: 7px;
  height: 7px;
  flex: none;
  border-radius: 50%;
  background: var(--ui-accent);
}

.status-indicator.error {
  background: var(--ui-red);
}

.status-indicator.running {
  animation: status-pulse 1.1s ease-in-out infinite;
}

@keyframes status-pulse {
  0%,
  100% {
    opacity: 1;
  }
  50% {
    opacity: 0.35;
  }
}

.operation-copy strong {
  flex: 0 0 auto;
  color: #8c4a32;
  font-size: 0.77rem;
  font-weight: 700;
}

.operation-copy span,
.operation-copy small,
.progress-count,
.elapsed {
  color: var(--ui-muted);
  font-size: 0.76rem;
}

.operation-copy small,
.notice-message,
.default-summary {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.notice-message {
  color: var(--ui-text-soft);
  font-weight: 560;
}

.operation-status.is-error .notice-message {
  color: var(--ui-red);
}

.default-summary {
  color: var(--ui-muted);
  font-variant-numeric: tabular-nums;
}

.operation-progress {
  flex: 0 0 auto;
}

.progress-track {
  width: 112px;
  height: 4px;
  overflow: hidden;
  border-radius: 999px;
  background: #dfd8cc;
}

.progress-track span {
  display: block;
  height: 100%;
  border-radius: inherit;
  background: var(--ui-accent);
  transition: width 120ms ease-out;
}

.progress-count,
.elapsed {
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.dismiss-notice {
  display: grid;
  width: 22px;
  height: 22px;
  min-height: 22px;
  flex: none;
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 4px;
  color: var(--ui-muted);
  background: transparent;
  font-size: 0.95rem;
  line-height: 1;
  cursor: pointer;
}

.dismiss-notice:hover {
  color: var(--ui-text);
  background: rgba(0, 0, 0, 0.06);
}
</style>
