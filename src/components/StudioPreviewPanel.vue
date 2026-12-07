<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  getStudioPluginStatus,
  installStudioPlugin,
  pingStudioPlugin,
  restoreStudioArmor,
  sendStudioPlCommand,
  setStudioIdleStanceLock,
  studioDiagStepCapture,
  studioDiagStepCleanup,
  studioDiagStepHotLoad,
  studioDiagStepSameSlotOverwrite,
  studioDiagStepSettleTiming,
  uninstallStudioPlugin,
  type StudioDiagShot,
  type StudioDiagStepResult,
  type StudioPluginStatus,
} from "../api/studioPreview";

const props = defineProps<{
  /** 仅在面板可见时低频轮询插件心跳，避免后台空转。 */
  active: boolean;
  /** 游戏目录变化时主动刷新一次检测结果。 */
  gameDirKey?: string | null;
  /** 本地已拍摄缓存的实机封面总数。 */
  coverCount?: number;
  /** 当前 MOD 库中支持实机拍摄的防具 MOD 总数。 */
  totalArmorCount?: number;
  /** 是否正在执行批量实机拍摄。 */
  batchRunning?: boolean;
  /** 猎人现身后额外等待高清贴图稳定的毫秒数。 */
  settleDelayMs?: number;
}>();

const emit = defineEmits<{
  batchCaptureUncaptured: [];
  updateSettleDelay: [ms: number];
}>();

const status = ref<StudioPluginStatus | null>(null);
const stepResults = ref<Record<string, StudioDiagStepResult>>({});
const lightboxShot = ref<StudioDiagShot | null>(null);
const activeTempSlotPl = ref<string | null>(null);
const runningStepId = ref<string | null>(null);
const error = ref("");
const feedback = ref("");
const isLoading = ref(false);
const isMutatingPlugin = ref(false);
const isDispatchingCommand = ref(false);
const customPlCode = ref("pl003");

let pollTimer: number | null = null;
const SLOT_LABELS = ["头", "身", "手", "腰", "脚"] as const;

const ORDERED_STEP_KEYS = [
  "test3_capture",
  "test2a_hot_load",
  "test2b_overwrite",
  "test4_timing",
  "cleanup",
] as const;

function visibleError(value: unknown) {
  return value instanceof Error ? value.message : String(value);
}

const connectionBadge = computed<{ label: string; tone: "neutral" | "warn" | "ok" | "error" }>(
  () => {
    const s = status.value;
    if (!s || !s.gameDirValid) {
      return { label: "未配置游戏目录", tone: "neutral" };
    }
    if (!s.pluginInstalled) {
      return { label: "插件未安装", tone: "neutral" };
    }
    if (s.heartbeatFresh && s.liveStatus) {
      if (s.liveStatus.state === "unsupported_build") {
        return { label: "版本校验未通过", tone: "error" };
      }
      if (s.liveStatus.playerFound) {
        return { label: "已就绪 · 可实时换装", tone: "ok" };
      }
      return { label: "游戏已连接 · 等待进入选档或据点", tone: "warn" };
    }
    if (!s.pluginUpToDate) {
      return { label: "插件有新版本", tone: "warn" };
    }
    return { label: "已安装 · 等待游戏启动", tone: "neutral" };
  },
);

const canSendLiveCommand = computed(() => {
  const s = status.value;
  return Boolean(
    s?.pluginInstalled &&
      s.heartbeatFresh &&
      s.liveStatus?.state !== "unsupported_build" &&
      runningStepId.value === null,
  );
});

const playerSourceText = computed(() => {
  const src = status.value?.liveStatus?.playerSource;
  if (src === "localOwner") return "本地联机玩家 (localOwner)";
  if (src === "firstSlot") return "选档/首个实体槽位 (firstSlot)";
  return "未定位到角色实体";
});

const currentPlLabels = computed(() => {
  if (status.value?.currentArmorPlLabels) {
    return status.value.currentArmorPlLabels;
  }
  return ["—", "—", "—", "—", "—"] as const;
});

const orderedResults = computed(() =>
  ORDERED_STEP_KEYS.map((key) => stepResults.value[key]).filter(
    (item): item is StudioDiagStepResult => Boolean(item),
  ),
);

const uncapturedArmorCount = computed(() =>
  Math.max(0, (props.totalArmorCount ?? 0) - (props.coverCount ?? 0)),
);

async function handleToggleStanceLock() {
  const currentlyLocked = Boolean(status.value?.liveStatus?.stanceLocked);
  isDispatchingCommand.value = true;
  error.value = "";
  feedback.value = "";
  try {
    const res = await setStudioIdleStanceLock(!currentlyLocked);
    status.value = res.status;
    feedback.value = !currentlyLocked
      ? `已下发正面待机站姿锁定指令（命令 #${res.commandId}），角色将保持正面标准站姿不乱动。`
      : `已解除正面待机站姿锁定（命令 #${res.commandId}）。`;
    window.setTimeout(() => void refreshStatus(true), 400);
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isDispatchingCommand.value = false;
  }
}

async function refreshStatus(silent = false) {
  if (!silent) {
    isLoading.value = true;
  }
  try {
    status.value = await getStudioPluginStatus();
    if (!silent) {
      error.value = "";
    }
  } catch (value) {
    if (!silent) {
      error.value = visibleError(value);
    }
  } finally {
    if (!silent) {
      isLoading.value = false;
    }
  }
}

async function handleInstallOrUpdate() {
  isMutatingPlugin.value = true;
  error.value = "";
  feedback.value = "";
  try {
    const wasInstalled = Boolean(status.value?.pluginInstalled);
    status.value = await installStudioPlugin();
    feedback.value = wasInstalled
      ? "实机预览插件已更新，下次启动 MHW 生效。"
      : "实机预览插件已安装到 nativePC/plugins/acumod_studio.dll，启动 MHW 进入选档界面或据点即可自动连接。";
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isMutatingPlugin.value = false;
  }
}

async function handleUninstall() {
  isMutatingPlugin.value = true;
  error.value = "";
  feedback.value = "";
  try {
    status.value = await uninstallStudioPlugin();
    stepResults.value = {};
    activeTempSlotPl.value = null;
    feedback.value = "已移除 AcuMod 实机预览插件与通信文件（未影响你的其他插件）。";
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isMutatingPlugin.value = false;
  }
}

async function applyPlCode(plCode: string, label?: string) {
  isDispatchingCommand.value = true;
  error.value = "";
  feedback.value = "";
  try {
    const res = await sendStudioPlCommand(plCode);
    status.value = res.status;
    const shown = label || res.resolvedPlCode || plCode;
    feedback.value = `已下发换装指令：${shown}（命令 #${res.commandId}），请观察游戏内角色变化。`;
    window.setTimeout(() => void refreshStatus(true), 400);
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isDispatchingCommand.value = false;
  }
}

async function applyCustomPlCode() {
  const raw = customPlCode.value.trim();
  if (!raw) {
    error.value = "请输入防具 pl 编号（例如 pl003、pl017 或 pl003_0000）。";
    return;
  }
  await applyPlCode(raw);
}

async function handleRestoreArmor() {
  isDispatchingCommand.value = true;
  error.value = "";
  feedback.value = "";
  try {
    const res = await restoreStudioArmor();
    status.value = res.status;
    feedback.value = `已下发还原外观指令（命令 #${res.commandId}）。`;
    window.setTimeout(() => void refreshStatus(true), 400);
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isDispatchingCommand.value = false;
  }
}

async function handlePing() {
  isDispatchingCommand.value = true;
  error.value = "";
  feedback.value = "";
  try {
    const res = await pingStudioPlugin();
    status.value = res.status;
    feedback.value = `已发送心跳探测（命令 #${res.commandId}）。`;
    window.setTimeout(() => void refreshStatus(true), 400);
  } catch (value) {
    error.value = visibleError(value);
  } finally {
    isDispatchingCommand.value = false;
  }
}

async function runDiagStep(
  stepId: string,
  runner: () => Promise<StudioDiagStepResult>,
  runningHint: string,
) {
  runningStepId.value = stepId;
  error.value = "";
  feedback.value = runningHint;
  try {
    const res = await runner();
    stepResults.value = { ...stepResults.value, [res.stepId]: res };
    activeTempSlotPl.value = res.activeTempSlotPl;
    feedback.value = `${res.title} 已完成。`;
    await refreshStatus(true);
  } catch (value) {
    error.value = visibleError(value);
    feedback.value = "";
  } finally {
    runningStepId.value = null;
  }
}

function startPolling() {
  stopPolling();
  void refreshStatus(false);
  pollTimer = window.setInterval(() => {
    if (props.active && !isMutatingPlugin.value && runningStepId.value === null) {
      void refreshStatus(true);
    }
  }, 1500);
}

function stopPolling() {
  if (pollTimer !== null) {
    window.clearInterval(pollTimer);
    pollTimer = null;
  }
}

watch(
  () => props.active,
  (isActive) => {
    if (isActive) {
      startPolling();
    } else {
      stopPolling();
    }
  },
);

watch(
  () => props.gameDirKey,
  () => {
    if (props.active) {
      void refreshStatus(false);
    }
  },
);

onMounted(() => {
  if (props.active) {
    startPolling();
  }
});

onBeforeUnmount(() => {
  stopPolling();
});
</script>

<template>
  <section class="panel secondary studio-preview-panel">
    <div class="studio-heading">
      <div>
        <div class="studio-title-row">
          <h2>实机预览引擎（MHW 原生插件）</h2>
          <span class="studio-badge" :class="`tone-${connectionBadge.tone}`">
            {{ connectionBadge.label }}
          </span>
        </div>
        <p>
          通过 Stracker's Loader 加载轻量级原生插件，在选档界面或据点直接调用游戏引擎热切换外观并抓图预览，仅修改内存渲染值，绝不修改存档文件。
        </p>
      </div>
      <div class="studio-actions">
        <button
          type="button"
          class="primary-btn"
          :disabled="isMutatingPlugin || !status?.gameDirValid || !status?.pluginBundledAvailable"
          @click="handleInstallOrUpdate"
        >
          {{
            isMutatingPlugin
              ? "处理中..."
              : status?.pluginInstalled
                ? status.pluginUpToDate
                  ? "重新校验安装"
                  : "更新插件"
                : "一键安装插件"
          }}
        </button>
        <button
          v-if="status?.pluginInstalled"
          type="button"
          class="secondary-btn"
          :disabled="isMutatingPlugin"
          @click="handleUninstall"
        >
          卸载插件
        </button>
        <button
          type="button"
          class="secondary-btn"
          :disabled="isLoading"
          @click="refreshStatus(false)"
        >
          刷新
        </button>
      </div>
    </div>

    <div v-if="status" class="studio-facts">
      <div class="studio-fact-card">
        <span>Stracker's Loader</span>
        <strong>
          {{
            status.strackerLoaderDetected
              ? status.pluginLoaderEnabled === false
                ? "已检测（但插件加载已关闭）"
                : "已就绪 (loader.dll)"
              : "未检测到 loader.dll"
          }}
        </strong>
      </div>

      <div class="studio-fact-card">
        <span>原生插件文件</span>
        <strong>
          {{
            status.pluginInstalled
              ? status.pluginUpToDate
                ? `已安装 · 最新版 (${status.liveStatus?.pluginVersion || "v0.3.1"})`
                : "已安装 · 有新版 v0.3.1（锁定选档正面站姿 #12348）"
              : "未安装"
          }}
        </strong>
      </div>

      <div class="studio-fact-card">
        <span>游戏进程心跳</span>
        <strong v-if="status.heartbeatFresh && status.liveStatus">
          在线 · PID {{ status.liveStatus.pid }}
        </strong>
        <strong v-else>未连接（请启动 MHW）</strong>
      </div>

      <div class="studio-fact-card">
        <span>实机立绘封面</span>
        <strong>
          已拍摄 {{ props.coverCount ?? 0 }} / {{ props.totalArmorCount ?? 0 }} 套防具
        </strong>
      </div>
    </div>

    <div
      v-if="status?.heartbeatFresh && status.liveStatus?.playerFound"
      class="studio-quick-shoot-bar"
    >
      <div class="studio-quick-shoot-text">
        <strong>MOD 库实机自动棚拍已就绪</strong>
        <span>
          可直接回到「MOD 库」点击单行相机图标拍摄，或在此一键补拍全部未拍摄防具（NTFS 零复制贴图，拍完自动清理并还原外观）。
        </span>
      </div>
      <div class="studio-quick-shoot-actions">
        <label class="studio-delay-picker" title="猎人模型加载现身后，额外等待高清贴图和布料稳定的时间">
          <span>稳定延迟</span>
          <select
            :value="props.settleDelayMs ?? 1000"
            :disabled="props.batchRunning"
            @change="emit('updateSettleDelay', Number(($event.target as HTMLSelectElement).value))"
          >
            <option :value="600">600ms（快速 SSD）</option>
            <option :value="1000">1000ms（标准推荐）</option>
            <option :value="1500">1500ms（稳妥高清）</option>
            <option :value="2200">2200ms（慢盘/4K大包）</option>
          </select>
        </label>
        <button
          v-if="status.liveStatus.stanceLockSupported"
          type="button"
          class="secondary-btn"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="handleToggleStanceLock"
        >
          {{ status.liveStatus.stanceLocked ? "解除正面站姿锁定" : "锁定正面站姿（方案 1）" }}
        </button>
        <button
          type="button"
          class="primary-btn"
          :disabled="props.batchRunning || uncapturedArmorCount === 0"
          @click="emit('batchCaptureUncaptured')"
        >
          {{
            props.batchRunning
              ? "批量拍摄中..."
              : uncapturedArmorCount > 0
                ? `一键补拍剩余 ${uncapturedArmorCount} 套防具`
                : "全部防具封面已拍齐"
          }}
        </button>
      </div>
    </div>

    <div v-if="status?.warnings.length" class="studio-warnings">
      <p v-for="warning in status.warnings" :key="warning">{{ warning }}</p>
    </div>

    <div
      v-if="status?.heartbeatFresh && status.liveStatus"
      class="studio-live-box"
    >
      <div class="studio-live-header">
        <div>
          <h3>实时换装联调（按 pl 编号）</h3>
          <p>
            当前 5 槽位：
            <span
              v-for="(pl, idx) in currentPlLabels"
              :key="idx"
              class="armor-chip"
            >
              {{ SLOT_LABELS[idx] }} {{ pl }}
            </span>
          </p>
          <p v-if="status.originalArmorPlLabels" class="studio-subtle">
            已记录原始外观：
            {{
              status.originalArmorPlLabels
                .map((pl, idx) => `${SLOT_LABELS[idx]} ${pl}`)
                .join(" / ")
            }}
          </p>
        </div>
        <div class="studio-live-meta">
          <span>定位：{{ status.liveStatus.playerFound ? playerSourceText : "等待进入选档" }}</span>
          <span>
            正面站姿锁定：{{
              status.liveStatus.stanceLockSupported
                ? status.liveStatus.stanceLocked
                  ? `已锁定 LMT #${status.liveStatus.lockedAnimId}`
                  : `就绪 · LMT #${status.liveStatus.currentAnimId} (${status.liveStatus.currentAnimFrame.toFixed(0)}/${status.liveStatus.maxAnimFrame.toFixed(0)}帧)`
                : "需更新至 v0.3.0 并重启游戏"
            }}
          </span>
          <span>最近回执：{{ status.liveStatus.lastCommandResult || "无" }}</span>
          <span v-if="status.liveStatus.lastError" class="studio-live-err">
            错误：{{ status.liveStatus.lastError }}
          </span>
        </div>
      </div>

      <div class="studio-test-controls">
        <button
          type="button"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="applyPlCode('pl001_0000', 'pl001_0000 (皮制)')"
        >
          pl001 (皮制)
        </button>
        <button
          type="button"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="applyPlCode('pl002_0000', 'pl002_0000 (猎人)')"
        >
          pl002 (猎人)
        </button>
        <button
          type="button"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="applyPlCode('pl003_0000', 'pl003_0000 (骨制·重置头发)')"
        >
          pl003 (骨制)
        </button>
        <button
          type="button"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="applyPlCode('pl011_0000', 'pl011_0000 (泥鱼龙)')"
        >
          pl011 (泥鱼龙)
        </button>
        <button
          type="button"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="applyPlCode('pl017_0000', 'pl017_0000 (巨甲)')"
        >
          pl017 (巨甲)
        </button>

        <form class="studio-custom-form" @submit.prevent="applyCustomPlCode">
          <input
            v-model="customPlCode"
            type="text"
            placeholder="pl 号，如 pl017"
            aria-label="自定义防具 pl 编号"
          />
          <button
            type="submit"
            :disabled="!canSendLiveCommand || isDispatchingCommand"
          >
            按 pl 号切换
          </button>
        </form>

        <button
          type="button"
          class="secondary-btn"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="handleRestoreArmor"
        >
          一键还原外观
        </button>
        <button
          type="button"
          class="secondary-btn"
          :disabled="!canSendLiveCommand || isDispatchingCommand"
          @click="handlePing"
        >
          Ping
        </button>
      </div>

      <details class="studio-diag-collapsible">
        <summary>
          <span>开发者分步诊断工具（窗口抓图 / NTFS 联接热加载 / 耗时采样）</span>
          <span v-if="activeTempSlotPl" class="studio-temp-badge">
            临时槽位：{{ activeTempSlotPl }}
          </span>
        </summary>
        <div class="studio-diag-steps">
          <p class="studio-subtle">
            用于排查异常环境：保持 MHW 停在选档界面，按需单步测试并在结束后点「清理临时槽位并还原外观」。
          </p>
          <div class="studio-step-buttons">
          <button
            type="button"
            :disabled="!canSendLiveCommand || isDispatchingCommand || !status.liveStatus.playerFound"
            @click="
              runDiagStep(
                'test3_capture',
                studioDiagStepCapture,
                '正在执行测试 3：抓取 MHW 窗口画面...'
              )
            "
          >
            {{ runningStepId === "test3_capture" ? "抓图中..." : "① 测试 3：窗口抓图" }}
          </button>

          <button
            type="button"
            :disabled="!canSendLiveCommand || isDispatchingCommand || !status.liveStatus.playerFound"
            @click="
              runDiagStep(
                'test2a_hot_load',
                studioDiagStepHotLoad,
                '正在执行测试 2a：热写入空闲 pl 槽位并切为 MOD A...'
              )
            "
          >
            {{ runningStepId === "test2a_hot_load" ? "热加载中..." : "② 测试 2a：热写入 MOD A" }}
          </button>

          <button
            type="button"
            :disabled="
              !canSendLiveCommand ||
              isDispatchingCommand ||
              !status.liveStatus.playerFound ||
              !activeTempSlotPl
            "
            @click="
              runDiagStep(
                'test2b_overwrite',
                studioDiagStepSameSlotOverwrite,
                '正在执行测试 2b：同槽位覆写 MOD B 并验证是否读盘...'
              )
            "
          >
            {{
              runningStepId === "test2b_overwrite"
                ? "覆写测试中..."
                : "③ 测试 2b：同槽位覆写 MOD B"
            }}
          </button>

          <button
            type="button"
            :disabled="!canSendLiveCommand || isDispatchingCommand || !status.liveStatus.playerFound"
            @click="
              runDiagStep(
                'test4_timing',
                studioDiagStepSettleTiming,
                '正在执行测试 4：+300ms / +800ms / +1500ms 耗时采样...'
              )
            "
          >
            {{ runningStepId === "test4_timing" ? "采样中..." : "④ 测试 4：加载耗时采样" }}
          </button>

          <button
            type="button"
            class="primary-btn"
            :disabled="runningStepId !== null"
            @click="
              runDiagStep(
                'cleanup',
                studioDiagStepCleanup,
                '正在清理临时测试槽位并还原猎人外观...'
              )
            "
          >
            {{ runningStepId === "cleanup" ? "清理中..." : "⑤ 清理临时槽位并还原外观" }}
          </button>
        </div>
        </div>
      </details>
    </div>

    <div v-if="orderedResults.length" class="studio-diag-results">
      <div
        v-for="res in orderedResults"
        :key="res.stepId"
        class="studio-step-result-card"
      >
        <div class="studio-step-result-head">
          <h3>{{ res.title }}</h3>
          <span
            class="studio-badge"
            :class="res.passedAutoCheck ? 'tone-ok' : 'tone-warn'"
          >
            {{ res.passedAutoCheck ? "程序检测通过" : "需人工重点核对" }}
          </span>
        </div>
        <p class="studio-step-summary">{{ res.summary }}</p>
        <p class="studio-step-verify">
          <strong>请你确认：</strong>{{ res.whatToVerify }}
        </p>

        <div v-if="res.shots.length" class="studio-shots-grid">
          <figure
            v-for="shot in res.shots"
            :key="shot.id"
            class="studio-shot-card clickable"
            title="点击查看大图"
            @click="lightboxShot = shot"
          >
            <img :src="shot.previewDataUrl" :alt="shot.label" />
            <figcaption>
              <strong>{{ shot.label }}</strong>
              <span>{{ shot.width }}×{{ shot.height }} · 非黑 {{ shot.nonBlackPercent }}% · 点击放大</span>
            </figcaption>
          </figure>
        </div>
      </div>
    </div>

    <div
      v-if="lightboxShot"
      class="studio-lightbox"
      @click.self="lightboxShot = null"
    >
      <div class="studio-lightbox-body">
        <div class="studio-lightbox-header">
          <strong>{{ lightboxShot.label }}（{{ lightboxShot.width }}×{{ lightboxShot.height }}）</strong>
          <button type="button" class="secondary-btn" @click="lightboxShot = null">关闭</button>
        </div>
        <img :src="lightboxShot.previewDataUrl" :alt="lightboxShot.label" />
      </div>
    </div>

    <p v-if="error" class="studio-message error">{{ error }}</p>
    <p v-else-if="feedback" class="studio-message success">{{ feedback }}</p>
  </section>
</template>

<style scoped>
.studio-preview-panel {
  display: grid;
  gap: 16px;
}

.studio-heading {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
}

.studio-title-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}

.studio-heading h2,
.studio-heading p,
.studio-live-header h3,
.studio-live-header p,
.studio-step-result-head h3,
.studio-step-summary,
.studio-step-verify,
.studio-message,
.studio-warnings p {
  margin: 0;
}

.studio-heading p {
  margin-top: 8px;
  color: #52645f;
  line-height: 1.5;
}

.studio-badge {
  display: inline-flex;
  align-items: center;
  padding: 2px 10px;
  border-radius: 999px;
  font-size: 0.78rem;
  font-weight: 700;
  border: 1px solid transparent;
}

.studio-badge.tone-neutral {
  color: #4f5e59;
  background: #f1f4f2;
  border-color: #d5dfdb;
}

.studio-badge.tone-warn {
  color: #8a5600;
  background: #fff6e0;
  border-color: #ebd29b;
}

.studio-badge.tone-ok {
  color: #1f6b50;
  background: #e6f6ef;
  border-color: #a9dbc6;
}

.studio-badge.tone-error {
  color: #a32626;
  background: #fdecec;
  border-color: #ebb7b7;
}

.studio-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 8px;
  flex-shrink: 0;
}

.studio-preview-panel button {
  min-height: 38px;
  padding: 0 14px;
  border: 1px solid #b9cbc4;
  border-radius: 5px;
  color: #24745b;
  background: #ffffff;
  font: inherit;
  font-weight: 700;
  cursor: pointer;
}

.studio-preview-panel button.primary-btn {
  color: #ffffff;
  background: #24745b;
  border-color: #24745b;
}

.studio-preview-panel button.secondary-btn {
  color: #445953;
  border-color: #cfd9d5;
}

.studio-preview-panel button:disabled {
  cursor: default;
  opacity: 0.55;
}

.studio-facts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
  gap: 12px;
}

.studio-fact-card {
  display: grid;
  gap: 5px;
  padding: 10px 12px;
  border: 1px solid #dce5e1;
  border-radius: 6px;
  background: #fafcfb;
}

.studio-fact-card span {
  font-size: 0.78rem;
  color: #5e706a;
}

.studio-fact-card strong {
  font-size: 0.9rem;
  color: #1f3932;
}

.studio-warnings {
  display: grid;
  gap: 6px;
  padding: 10px 12px;
  border: 1px solid #ecd39c;
  border-radius: 6px;
  background: #fffaf0;
  color: #7c4d00;
  font-size: 0.88rem;
}

.studio-live-box {
  display: grid;
  gap: 14px;
  padding: 14px;
  border: 1px solid #cfe0d9;
  border-radius: 6px;
  background: #f5faf7;
}

.studio-live-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.studio-live-header h3 {
  font-size: 0.95rem;
  color: #1c3a32;
  margin-bottom: 6px;
}

.studio-live-header p {
  font-size: 0.86rem;
  color: #365249;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.studio-subtle {
  margin-top: 4px !important;
  color: #60756e !important;
  font-size: 0.8rem !important;
  line-height: 1.45;
}

.armor-chip {
  display: inline-block;
  padding: 2px 7px;
  border-radius: 4px;
  background: #ffffff;
  border: 1px solid #cbe0d7;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 0.78rem;
  color: #1f4c3d;
}

.studio-live-meta {
  display: grid;
  gap: 3px;
  font-size: 0.8rem;
  color: #4f645d;
  text-align: right;
}

.studio-live-err {
  color: #b42318;
  font-weight: 600;
}

.studio-test-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.studio-custom-form {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.studio-custom-form input {
  width: 132px;
  min-height: 38px;
  padding: 0 10px;
  border: 1px solid #bdccc7;
  border-radius: 4px;
  color: #203b34;
  background: #ffffff;
  font: inherit;
}

.studio-diag-steps {
  display: grid;
  gap: 10px;
  padding-top: 12px;
  border-top: 1px dashed #c4d7cf;
}

.studio-diag-steps-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.studio-diag-steps-header strong {
  font-size: 0.9rem;
  color: #1b3a31;
}

.studio-temp-badge {
  display: inline-flex;
  align-items: center;
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 0.78rem;
  font-weight: 700;
  color: #8a5600;
  background: #fff6e0;
  border: 1px solid #ebd29b;
}

.studio-step-buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.studio-diag-results {
  display: grid;
  gap: 12px;
}

.studio-step-result-card {
  display: grid;
  gap: 8px;
  padding: 12px 14px;
  border: 1px solid #d4e0db;
  border-radius: 6px;
  background: #ffffff;
}

.studio-step-result-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}

.studio-step-result-head h3 {
  font-size: 0.92rem;
  color: #1c3a32;
}

.studio-step-summary {
  font-size: 0.85rem;
  color: #324c44;
  line-height: 1.45;
}

.studio-step-verify {
  padding: 8px 10px;
  border-radius: 5px;
  background: #f2f8f5;
  border-left: 3px solid #24745b;
  font-size: 0.84rem;
  color: #1d4438;
  line-height: 1.45;
}

.studio-shots-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 12px;
}

.studio-shot-card {
  margin: 0;
  display: grid;
  gap: 6px;
  padding: 8px;
  border: 1px solid #dce5e1;
  border-radius: 6px;
  background: #fafcfb;
}

.studio-shot-card.clickable {
  cursor: zoom-in;
}

.studio-shot-card.clickable:hover {
  border-color: #24745b;
}

.studio-lightbox {
  position: fixed;
  inset: 0;
  z-index: 2000;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(12, 18, 16, 0.78);
}

.studio-lightbox-body {
  display: grid;
  gap: 10px;
  max-width: min(1160px, 94vw);
  max-height: 92vh;
  padding: 14px;
  border-radius: 8px;
  background: #ffffff;
}

.studio-lightbox-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.studio-lightbox-body img {
  max-width: 100%;
  max-height: calc(92vh - 80px);
  border-radius: 5px;
  object-fit: contain;
  background: #0d1110;
}

.studio-shot-card img {
  width: 100%;
  aspect-ratio: 16 / 9;
  object-fit: cover;
  border-radius: 4px;
  background: #141918;
  display: block;
}

.studio-shot-card figcaption {
  display: grid;
  gap: 2px;
}

.studio-shot-card figcaption strong {
  font-size: 0.8rem;
  color: #1f3932;
}

.studio-shot-card figcaption span {
  font-size: 0.74rem;
  color: #60756e;
}

.studio-message {
  font-size: 0.88rem;
}

.studio-message.error {
  color: #b42318;
}

.studio-message.success {
  color: #1f6b50;
}

.studio-quick-shoot-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  flex-wrap: wrap;
  padding: 12px 14px;
  border: 1px solid #bcd8ce;
  border-radius: 8px;
  background: #edf7f3;
}

.studio-quick-shoot-text {
  display: grid;
  gap: 3px;
  flex: 1 1 260px;
}

.studio-quick-shoot-text strong {
  font-size: 0.9rem;
  color: #174c3a;
}

.studio-quick-shoot-text span {
  font-size: 0.8rem;
  color: #46655c;
}

.studio-quick-shoot-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.studio-delay-picker {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 0.8rem;
  color: #305448;
}

.studio-delay-picker select {
  padding: 5px 8px;
  border: 1px solid #b6d1c7;
  border-radius: 6px;
  background: #ffffff;
  color: #1c3a30;
  font-size: 0.8rem;
}

.studio-diag-collapsible {
  margin-top: 10px;
  border-top: 1px dashed #d3e1dc;
  padding-top: 10px;
}

.studio-diag-collapsible > summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  cursor: pointer;
  font-size: 0.84rem;
  font-weight: 600;
  color: #3d5c52;
  user-select: none;
}

.studio-diag-collapsible > summary:hover {
  color: #1d5744;
}
</style>
