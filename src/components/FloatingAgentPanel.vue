<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import MarkdownIt from "markdown-it";
import { nextTick, ref, watch } from "vue";
import { l, localizeBackendText, uiLanguage } from "../i18n";
import {
  cancelAgentActionPlan,
  clearAgentSession,
  confirmAgentActionPlan,
  getAgentSettings,
  startAgentTurn,
  type AgentActionPlan,
  type AgentActionResult,
  type AgentEvent,
  type AgentKnowledgeEvidence,
  type AgentSettings,
} from "../api/agent";

interface ChatMessage {
  id: number;
  role: "user" | "assistant";
  text: string;
  complete: boolean;
  renderedHtml: string;
  actionPlans: VisibleActionPlan[];
  knowledgeEvidence: AgentKnowledgeEvidence[];
}

interface VisibleActionPlan {
  plan: AgentActionPlan;
  status: "pending" | "executing" | "completed" | "partiallyFailed" | "cancelled" | "failed";
  result: AgentActionResult | null;
  error: string;
}

const props = defineProps<{
  open: boolean;
  operationBusy?: boolean;
}>();

const emit = defineEmits<{
  openPanel: [];
  close: [];
  openSettings: [];
  workspaceChanged: [];
}>();

const settings = ref<AgentSettings | null>(null);
const messages = ref<ChatMessage[]>([]);
const input = ref("");
const statusMessage = ref("");
const error = ref("");
const isLoadingSettings = ref(false);
const isSending = ref(false);
const activePlanId = ref("");
const messageList = ref<HTMLElement | null>(null);
const shouldAutoScroll = ref(true);
let nextMessageId = 1;
let pendingRenderFrame: number | null = null;
let pendingRenderMessage: ChatMessage | null = null;

// 开启 linkify 自动将裸 https:// 链接转为可点击超链接，关闭模糊匹配避免误把 MOD 文件名识别为域名。
const markdown = new MarkdownIt({
  html: false,
  breaks: true,
  linkify: true,
  typographer: false,
});
markdown.linkify.set({ fuzzyLink: false, fuzzyEmail: false });

// AI 回答不加载远程图片，避免 Markdown 内容在用户不知情时发起额外网络请求。
markdown.renderer.rules.image = (tokens, index) =>
  markdown.utils.escapeHtml(tokens[index]?.content ?? "");

function visibleError(value: unknown) {
  return localizeBackendText(value instanceof Error ? value.message : String(value));
}

function renderedMarkdown(message: ChatMessage) {
  return message.renderedHtml || markdown.render(message.text || l("正在整理回答...", "Preparing answer..."));
}

function renderAssistantMarkdown(message: ChatMessage) {
  try {
    message.renderedHtml = markdown.render(message.text || l("正在整理回答...", "Preparing answer..."));
  } catch {
    message.renderedHtml = "";
    error.value = l(
      "AcuAI 回答的 Markdown 渲染失败，已保留原始文本。",
      "Failed to render AcuAI Markdown response; showing raw text instead.",
    );
  }
}

/** 流式输出期间按帧节流渲染 Markdown，避免原始符号闪烁和最后整块跳动。 */
function scheduleStreamingMarkdownRender(message: ChatMessage) {
  pendingRenderMessage = message;
  if (pendingRenderFrame !== null) {
    return;
  }
  pendingRenderFrame = requestAnimationFrame(() => {
    pendingRenderFrame = null;
    if (pendingRenderMessage) {
      renderAssistantMarkdown(pendingRenderMessage);
      pendingRenderMessage = null;
    }
  });
}

async function openMarkdownLink(event: MouseEvent) {
  const target = event.target instanceof Element ? event.target.closest("a") : null;
  const href = target?.getAttribute("href");
  if (!href) {
    return;
  }

  event.preventDefault();
  try {
    const url = new URL(href);
    if (url.protocol !== "http:" && url.protocol !== "https:") {
      throw new Error(l("不支持的链接协议", "Unsupported link protocol"));
    }
    await openUrl(url.toString());
  } catch {
    error.value = l("无法打开回答中的链接。", "Unable to open the link in the response.");
  }
}

function handleMessageListScroll(event: Event) {
  const list = event.currentTarget as HTMLElement;
  // 用户主动上滑阅读时，不再让后续流式片段抢回滚动位置。
  shouldAutoScroll.value = list.scrollHeight - list.scrollTop - list.clientHeight <= 24;
}

async function scrollToLatest(force = false) {
  await nextTick();
  if (messageList.value && (force || shouldAutoScroll.value)) {
    messageList.value.scrollTop = messageList.value.scrollHeight;
  }
}

async function loadSettings() {
  isLoadingSettings.value = true;
  error.value = "";
  try {
    settings.value = await getAgentSettings();
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isLoadingSettings.value = false;
  }
}

function applyAgentEvent(event: AgentEvent, assistant: ChatMessage) {
  if (event.kind === "textReset") {
    assistant.text = "";
    assistant.renderedHtml = "";
  }
  if (event.kind === "textDelta" && event.text) {
    assistant.text += event.text;
    scheduleStreamingMarkdownRender(assistant);
    void scrollToLatest();
  }
  if (event.kind === "started" || event.kind === "toolStarted" || event.kind === "toolFinished") {
    statusMessage.value = localizeBackendText(event.message ?? "");
  }
  if (event.kind === "completed") {
    statusMessage.value = "";
  }
  if (event.kind === "planReady" && event.plan) {
    const known = assistant.actionPlans.some((item) => item.plan.planId === event.plan?.planId);
    if (!known) {
      // 计划属于生成它的这一轮回复，后续对话不会把历史计划挤到列表末尾。
      assistant.actionPlans.push({
        plan: event.plan,
        status: "pending",
        result: null,
        error: "",
      });
      void scrollToLatest();
    }
  }
  if (event.kind === "knowledgeEvidenceReady") {
    const known = new Set(assistant.knowledgeEvidence.map((item) => item.evidenceId));
    for (const item of event.knowledgeEvidence) {
      if (!known.has(item.evidenceId)) {
        assistant.knowledgeEvidence.push(item);
      }
    }
    void scrollToLatest();
  }
  if (event.kind === "failed") {
    error.value = localizeBackendText(event.message ?? l("AcuAI 回答失败。", "AcuAI failed to respond."));
    statusMessage.value = "";
  }
}

async function sendMessage() {
  const message = input.value.trim();
  if (!message || isSending.value) {
    return;
  }

  await loadSettings();
  if (!settings.value?.apiKeyConfigured) {
    error.value = l(
      "请先在设置中配置 DeepSeek 访问密钥。",
      "Please configure your DeepSeek API key in Settings first.",
    );
    return;
  }

  const userMessage: ChatMessage = {
    id: nextMessageId++,
    role: "user",
    text: message,
    complete: true,
    renderedHtml: "",
    actionPlans: [],
    knowledgeEvidence: [],
  };
  const assistantMessage: ChatMessage = {
    id: nextMessageId++,
    role: "assistant",
    text: "",
    complete: false,
    renderedHtml: "",
    actionPlans: [],
    knowledgeEvidence: [],
  };
  messages.value.push(userMessage, assistantMessage);
  input.value = "";
  error.value = "";
  statusMessage.value = l("正在连接 DeepSeek V4", "Connecting to DeepSeek V4");
  isSending.value = true;
  await scrollToLatest(true);

  try {
    const result = await startAgentTurn(message, (event) => {
      applyAgentEvent(event, assistantMessage);
    });
    if (!assistantMessage.text.trim()) {
      assistantMessage.text = result.message;
    }
  } catch (value) {
    if (!error.value) {
      error.value = visibleError(value);
    }
  } finally {
    isSending.value = false;
    statusMessage.value = "";
    if (!assistantMessage.text.trim() && error.value) {
      messages.value = messages.value.filter((item) => item.id !== assistantMessage.id);
    } else {
      renderAssistantMarkdown(assistantMessage);
      assistantMessage.complete = true;
    }
    await scrollToLatest();
  }
}

async function sendQuickPrompt(prompt: string) {
  if (isSending.value) {
    return;
  }
  input.value = prompt;
  await sendMessage();
}

function knowledgeEvidenceMeta(item: AgentKnowledgeEvidence) {
  const tier = {
    localVerified: l("本地数值资料", "Local verified data"),
    localReference: l("本地参考资料", "Local reference"),
    localAnalysis: l("本地文件分析", "Local file analysis"),
    webReference: l("联网参考资料", "Web reference"),
  }[item.sourceTier];
  return l(
    `${tier} · ${item.sourceTitle || item.packId} · 可信度 ${Math.round(item.confidence * 100)}%`,
    `${tier} · ${item.sourceTitle || item.packId} · Confidence ${Math.round(item.confidence * 100)}%`,
  );
}

async function clearConversation() {
  if (isSending.value) {
    return;
  }
  error.value = "";
  try {
    await clearAgentSession();
    messages.value = [];
  } catch (value) {
    error.value = visibleError(value);
  }
}

function planExpiryLabel(plan: AgentActionPlan) {
  return new Date(plan.expiresAtUnixSeconds * 1000).toLocaleTimeString(uiLanguage.value === "en" ? "en-US" : "zh-CN", {
    hour: "2-digit",
    minute: "2-digit",
  });
}

async function confirmPlan(item: VisibleActionPlan) {
  if (activePlanId.value || props.operationBusy || item.status !== "pending") {
    return;
  }
  activePlanId.value = item.plan.planId;
  item.status = "executing";
  item.error = "";
  error.value = "";
  try {
    const result = await confirmAgentActionPlan(item.plan.planId);
    item.result = result;
    item.status = result.status;
    emit("workspaceChanged");
  } catch (value) {
    const rawMessage = value instanceof Error ? value.message : String(value);
    const message = localizeBackendText(rawMessage);
    item.error = message;
    if (rawMessage.startsWith("正在执行")) {
      // 仅因后台有其它任务在运行而暂未消费计划，保留待确认状态允许稍后重试。
      item.status = "pending";
    } else {
      item.status = "failed";
      emit("workspaceChanged");
    }
  } finally {
    activePlanId.value = "";
  }
}

async function cancelPlan(item: VisibleActionPlan) {
  if (activePlanId.value || item.status !== "pending") {
    return;
  }
  activePlanId.value = item.plan.planId;
  item.error = "";
  try {
    const result = await cancelAgentActionPlan(item.plan.planId);
    item.result = result;
    item.status = "cancelled";
  } catch (value) {
    item.error = visibleError(value);
  } finally {
    activePlanId.value = "";
  }
}

function openSettings() {
  emit("openSettings");
  emit("close");
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      void loadSettings();
      void scrollToLatest();
    }
  },
  { immediate: true },
);
</script>

<template>
  <section class="agent-panel" aria-label="AcuAI">
    <header class="agent-header">
      <div class="agent-brand">
        <p>Acumen MOD Manager</p>
        <h2>AcuAI</h2>
      </div>
      <div class="header-actions">
        <button type="button" :title="l('清空当前对话', 'Clear current conversation')" :disabled="isSending" @click="clearConversation">
          {{ l("清空对话", "Clear chat") }}
        </button>
      </div>
    </header>

    <div v-if="isLoadingSettings && !settings" class="agent-empty">{{ l("正在读取 AcuAI 设置...", "Loading AcuAI settings...") }}</div>
    <div v-else-if="!settings?.apiKeyConfigured" class="agent-empty">
      <strong>{{ l("尚未配置 DeepSeek 访问密钥", "DeepSeek API key not configured") }}</strong>
      <span>{{ l("配置后可用自然语言管理本地 MOD、冲突与搜索 MOD 页面。", "Configure it to manage local MODs, resolve conflicts, and search MOD pages in natural language.") }}</span>
      <button type="button" class="primary-action" @click="openSettings">{{ l("前往设置", "Open Settings") }}</button>
    </div>
    <template v-else>
      <div ref="messageList" class="message-list" aria-live="polite" @scroll.passive="handleMessageListScroll">
        <div v-if="messages.length === 0" class="welcome-message">
          <strong>{{ l("DeepSeek V4 已就绪", "DeepSeek V4 ready") }}</strong>
          <span>{{ l("可以用自然语言查询、启停、调整冲突或改绑本地 MOD，也可以让助手联网搜索 MOD 页面（下载后直接拖入窗口导入）。", "Use natural language to query, toggle, resolve conflicts, or remap local MODs, or search online MOD pages (drag downloaded archives into the window to import).") }}</span>
          <div class="agent-quick-actions">
            <button
              type="button"
              @click="sendQuickPrompt(l('帮我列出当前已启用的 MOD 和冲突情况', 'List my currently enabled MODs and any conflicts'))"
            >
              {{ l("查看已启用与冲突", "Enabled MODs & conflicts") }}
            </button>
            <button
              type="button"
              @click="sendQuickPrompt(l('帮我找几个高评价的太刀外观 MOD', 'Find some highly rated Long Sword appearance MODs'))"
            >
              {{ l("搜索太刀 MOD", "Search Long Sword MODs") }}
            </button>
          </div>
        </div>

        <template v-for="message in messages" :key="message.id">
          <div class="chat-message" :class="message.role">
            <span class="chat-sender">{{ message.role === "user" ? l("你", "You") : "AcuAI" }}</span>
            <div
              v-if="message.role === 'assistant'"
              class="message-content markdown-body"
              @click="openMarkdownLink"
              v-html="renderedMarkdown(message)"
            />
            <p v-else class="user-bubble">{{ message.text }}</p>
          </div>

          <details
            v-if="message.role === 'assistant' && message.knowledgeEvidence.length"
            class="knowledge-evidence-card"
          >
            <summary>{{ l(`本次实际资料来源（${message.knowledgeEvidence.length}）`, `Sources used (${message.knowledgeEvidence.length})`) }}</summary>
            <ul>
              <li v-for="item in message.knowledgeEvidence" :key="item.evidenceId">
                <a
                  v-if="item.sourceUrl"
                  :href="item.sourceUrl"
                  @click="openMarkdownLink"
                >{{ item.title }}</a>
                <span v-else>{{ item.title }}</span>
                <small>{{ knowledgeEvidenceMeta(item) }}</small>
              </li>
            </ul>
          </details>

          <section
            v-for="item in message.actionPlans"
            :key="item.plan.planId"
            class="action-plan-card"
            :class="{ destructive: item.plan.destructive }"
          >
            <div class="plan-heading">
              <div>
                <strong>{{ localizeBackendText(item.plan.title) }}</strong>
                <span>{{ l(`${item.plan.targetCount} 个目标 · ${planExpiryLabel(item.plan)} 前有效`, `${item.plan.targetCount} targets · valid until ${planExpiryLabel(item.plan)}`) }}</span>
              </div>
              <span class="plan-status">
                {{
                  item.status === "pending"
                    ? l("待确认", "Pending")
                    : item.status === "executing"
                      ? l("执行中", "Running")
                      : item.status === "cancelled"
                        ? l("已取消", "Cancelled")
                        : item.status === "failed"
                          ? l("执行失败", "Failed")
                          : item.status === "partiallyFailed"
                            ? l("部分失败", "Partially failed")
                            : l("已完成", "Completed")
                }}
              </span>
            </div>
            <p>{{ localizeBackendText(item.plan.summary) }}</p>

            <details open>
              <summary>{{ l(`查看全部目标（${item.plan.targetCount}）`, `View all targets (${item.plan.targetCount})`) }}</summary>
              <ol class="plan-targets">
                <li v-for="target in item.plan.targets" :key="`${target.modId}:${target.detail}`">
                  <strong>{{ target.name }}</strong>
                  <span>{{ localizeBackendText(target.detail) }}</span>
                </li>
              </ol>
            </details>

            <details v-if="item.plan.warnings.length" open class="plan-warnings">
              <summary>{{ l(`注意事项（${item.plan.warnings.length}）`, `Notes (${item.plan.warnings.length})`) }}</summary>
              <ul>
                <li v-for="warning in item.plan.warnings" :key="warning">{{ localizeBackendText(warning) }}</li>
              </ul>
            </details>

            <div v-if="item.result" class="plan-result">
              <strong>{{ localizeBackendText(item.result.message) }}</strong>
              <span v-if="item.result.failedCount">
                {{ l(`成功 ${item.result.succeededCount}，失败 ${item.result.failedCount}`, `Succeeded ${item.result.succeededCount}, failed ${item.result.failedCount}`) }}
              </span>
              <ul v-if="item.result.warnings.length">
                <li v-for="warning in item.result.warnings" :key="warning">{{ localizeBackendText(warning) }}</li>
              </ul>
            </div>
            <p v-if="item.error" class="plan-error">{{ item.error }}</p>

            <div v-if="item.status === 'pending'" class="plan-actions">
              <button
                type="button"
                :disabled="isSending || Boolean(activePlanId)"
                @click="cancelPlan(item)"
              >
                {{ l("取消", "Cancel") }}
              </button>
              <button
                type="button"
                class="confirm-plan-button"
                :class="{ danger: item.plan.destructive }"
                :disabled="isSending || Boolean(activePlanId) || Boolean(props.operationBusy)"
                @click="confirmPlan(item)"
              >
                {{ props.operationBusy ? l("等待当前任务", "Waiting for current task") : l("确认执行", "Confirm & run") }}
              </button>
            </div>
          </section>
        </template>
      </div>

      <div v-if="statusMessage" class="agent-status">{{ statusMessage }}</div>
      <div v-if="error" class="agent-error">{{ error }}</div>

      <form class="agent-composer" @submit.prevent="sendMessage">
        <textarea
          v-model="input"
          rows="3"
          maxlength="4000"
          :disabled="isSending"
          :placeholder="l('询问本地 MOD，或描述想找的 MHW MOD（Enter 发送，Shift+Enter 换行）', 'Ask about local MODs or describe an MHW MOD to find (Enter to send, Shift+Enter for newline)')"
          @keydown.enter.exact.prevent="sendMessage"
        />
        <button type="submit" class="send-button" :disabled="isSending || !input.trim()">
          {{ isSending ? l("回答中", "Replying") : l("发送", "Send") }}
        </button>
      </form>
    </template>
  </section>
</template>

<style scoped>
/* 独立页模式：填满右侧工作区内容高度，不再以悬浮窗遮挡其它页面。 */
.agent-panel {
  display: flex;
  width: 100%;
  height: 100%;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--ui-border);
  border-radius: 10px;
  color: var(--ui-text-soft);
  background: #ffffff;
}

.agent-header {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--ui-border);
  background: #ffffff;
}

.agent-brand p,
.agent-brand h2 {
  margin: 0;
}

.agent-brand p {
  color: #9a543c;
  font-size: 0.7rem;
  font-weight: 700;
  letter-spacing: 0.02em;
}

.agent-brand h2 {
  margin-top: 1px;
  color: var(--ui-text);
  font-size: 0.94rem;
}

.header-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.agent-panel button {
  min-height: 30px;
  padding: 0 10px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 6px;
  color: var(--ui-text-soft);
  background: #ffffff;
  font: inherit;
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
}

.agent-panel button:hover:not(:disabled) {
  border-color: #bfb8ac;
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

.agent-panel button:disabled {
  cursor: default;
  opacity: 0.5;
}

.agent-panel .close-button {
  display: grid;
  width: 30px;
  height: 30px;
  padding: 0;
  place-items: center;
  font-size: 1.15rem;
  font-weight: 400;
  line-height: 1;
}

.agent-empty {
  display: grid;
  gap: 8px;
  align-content: center;
  justify-items: start;
  min-height: 200px;
  padding: 24px 20px;
  color: var(--ui-muted);
  font-size: 0.85rem;
}

.agent-empty strong,
.welcome-message strong {
  color: var(--ui-text);
  font-size: 0.9rem;
}

.message-list {
  display: flex;
  min-height: 0;
  min-width: 0;
  flex: 1 1 auto;
  flex-direction: column;
  gap: 16px;
  overflow-y: auto;
  padding: 18px 20px;
  background: #f5f3ed;
}

.welcome-message {
  display: grid;
  gap: 8px;
  padding: 14px 16px;
  border: 1px solid var(--ui-border);
  border-radius: 10px;
  color: var(--ui-muted);
  background: #ffffff;
  font-size: 0.84rem;
  line-height: 1.55;
}

.agent-quick-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 4px;
}

/* 对话外层保持透明，避免在“你 / AcuAI”标签周围产生残余底色框。 */
.chat-message {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
  background: transparent;
  border: none;
  padding: 0;
}

.chat-message.user {
  align-self: flex-end;
  align-items: flex-end;
  max-width: 82%;
}

.chat-message.assistant {
  align-self: flex-start;
  align-items: flex-start;
  width: 100%;
  max-width: 96%;
}

.chat-sender {
  padding: 0 4px;
  color: var(--ui-muted);
  font-size: 0.72rem;
  font-weight: 700;
  line-height: 1.2;
}

.user-bubble {
  margin: 0;
  padding: 10px 14px;
  border: 1px solid #dfd0c0;
  border-radius: 12px 12px 4px 12px;
  color: var(--ui-text);
  background: #efe7dc;
  font-size: 0.86rem;
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

/* Markdown 渲染结果必须使用 normal 空白处理，否则 HTML 标签间的换行会被撑成大段空白。 */
.message-content.markdown-body {
  width: 100%;
  min-width: 0;
  padding: 13px 16px;
  border: 1px solid var(--ui-border);
  border-radius: 4px 12px 12px 12px;
  color: var(--ui-text-soft);
  background: #ffffff;
  font-size: 0.86rem;
  line-height: 1.6;
  white-space: normal;
  overflow-wrap: anywhere;
}

.markdown-body :deep(:first-child) {
  margin-top: 0;
}

.markdown-body :deep(:last-child) {
  margin-bottom: 0;
}

.markdown-body :deep(p),
.markdown-body :deep(ul),
.markdown-body :deep(ol),
.markdown-body :deep(pre),
.markdown-body :deep(blockquote),
.markdown-body :deep(table) {
  margin: 0 0 0.65em;
}

.markdown-body :deep(ul),
.markdown-body :deep(ol) {
  padding-left: 1.4em;
}

.markdown-body :deep(li) {
  margin: 0.25em 0;
}

.markdown-body :deep(li > p) {
  margin: 0 0 0.35em;
}

.markdown-body :deep(li > p:last-child) {
  margin-bottom: 0;
}

.markdown-body :deep(li > ul),
.markdown-body :deep(li > ol) {
  margin-top: 0.25em;
  margin-bottom: 0.25em;
}

.markdown-body :deep(h1),
.markdown-body :deep(h2),
.markdown-body :deep(h3),
.markdown-body :deep(h4) {
  margin: 0.9em 0 0.4em;
  color: var(--ui-text);
  font-size: 0.94rem;
  line-height: 1.38;
}

.markdown-body :deep(code) {
  padding: 0.08em 0.32em;
  border-radius: 4px;
  color: #743f2c;
  background: #f1eee7;
  font-family: Consolas, "Courier New", monospace;
  font-size: 0.83em;
}

.markdown-body :deep(pre) {
  overflow-x: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  padding: 10px 12px;
  border: 1px solid var(--ui-border);
  border-radius: 6px;
  background: #f5f2eb;
}

.markdown-body :deep(pre code) {
  padding: 0;
  background: transparent;
}

.markdown-body :deep(blockquote) {
  padding: 2px 0 2px 10px;
  border-left: 3px solid var(--ui-accent);
  color: var(--ui-muted);
}

.markdown-body :deep(a) {
  color: #b45334;
  text-decoration: underline;
  text-underline-offset: 2px;
  cursor: pointer;
  word-break: break-all;
}

.markdown-body :deep(a:hover) {
  color: #8c3b20;
}

.markdown-body :deep(table) {
  display: table;
  width: 100%;
  min-width: 0;
  max-width: 100%;
  table-layout: fixed;
  border-collapse: collapse;
}

.markdown-body :deep(th),
.markdown-body :deep(td) {
  padding: 6px 8px;
  border: 1px solid var(--ui-border-strong);
  text-align: left;
  vertical-align: top;
  overflow-wrap: anywhere;
  word-break: break-word;
}

.markdown-body :deep(th) {
  color: var(--ui-text);
  background: #efede7;
}

.knowledge-evidence-card {
  display: grid;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid var(--ui-border);
  border-radius: 8px;
  color: var(--ui-text-soft);
  background: #ffffff;
  font-size: 0.76rem;
}

.knowledge-evidence-card summary {
  cursor: pointer;
  font-weight: 700;
}

.knowledge-evidence-card ul {
  display: grid;
  gap: 6px;
  margin: 0;
  padding-left: 18px;
}

.knowledge-evidence-card li {
  display: grid;
  gap: 2px;
}

.knowledge-evidence-card a {
  color: #b45334;
  font-weight: 600;
  text-decoration: underline;
  cursor: pointer;
}

.knowledge-evidence-card small {
  color: var(--ui-muted);
}

.action-plan-card {
  display: grid;
  gap: 10px;
  padding: 13px 15px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 10px;
  color: var(--ui-text-soft);
  background: #ffffff;
  font-size: 0.8rem;
}

.action-plan-card.destructive {
  border-color: #d8a59b;
  background: #fffaf8;
}

.action-plan-card p,
.action-plan-card ul,
.action-plan-card ol {
  margin: 0;
}

.plan-heading,
.plan-heading > div,
.plan-targets li,
.plan-result {
  display: grid;
  gap: 3px;
}

.plan-heading {
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: start;
  gap: 8px;
}

.plan-heading span,
.plan-targets span,
.plan-result span {
  color: var(--ui-muted);
}

.plan-status {
  padding: 2px 7px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 5px;
  white-space: nowrap;
  background: #fbfaf7;
}

.action-plan-card details summary {
  cursor: pointer;
  color: var(--ui-text);
  font-weight: 700;
}

.plan-targets,
.plan-warnings ul,
.plan-result ul {
  display: grid;
  gap: 6px;
  max-height: 180px;
  overflow-y: auto;
  margin-top: 7px;
  padding-left: 20px;
}

.plan-warnings {
  color: #8c521d;
}

.plan-result {
  padding: 8px 10px;
  border: 1px solid var(--ui-border);
  border-radius: 6px;
  background: #fbfaf7;
}

.plan-error {
  color: var(--ui-red);
}

.plan-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.agent-panel .confirm-plan-button,
.agent-panel .send-button,
.agent-panel .primary-action {
  border-color: var(--ui-accent);
  color: #ffffff;
  background: var(--ui-accent);
}

.agent-panel .confirm-plan-button:hover:not(:disabled),
.agent-panel .send-button:hover:not(:disabled),
.agent-panel .primary-action:hover:not(:disabled) {
  border-color: var(--ui-accent-hover);
  color: #ffffff;
  background: var(--ui-accent-hover);
}

.agent-panel .confirm-plan-button.danger {
  border-color: var(--ui-red);
  color: #ffffff;
  background: var(--ui-red);
}

.agent-status,
.agent-error {
  flex: 0 0 auto;
  padding: 8px 16px;
  border-top: 1px solid var(--ui-border);
  color: var(--ui-muted);
  background: #ffffff;
  font-size: 0.78rem;
}

.agent-error {
  color: var(--ui-red);
  background: var(--ui-red-soft);
}

.agent-composer {
  display: grid;
  flex: 0 0 auto;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 10px;
  padding: 12px 16px;
  border-top: 1px solid var(--ui-border);
  background: #ffffff;
}

.agent-composer textarea {
  min-width: 0;
  resize: none;
  padding: 9px 11px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 8px;
  color: var(--ui-text);
  background: #ffffff;
  font: inherit;
  font-size: 0.84rem;
  line-height: 1.45;
}

.agent-composer textarea::placeholder {
  color: var(--ui-dim);
}

.agent-composer .send-button {
  align-self: end;
  min-height: 36px;
  padding: 0 14px;
}

@media (max-width: 520px) {
  .agent-panel {
    border-radius: 6px;
  }
}
</style>
