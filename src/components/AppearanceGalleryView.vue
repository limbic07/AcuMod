<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import type { InstalledModSummary } from "../api/modLibrary";
import {
  getStudioPluginStatus,
  getStudioPreviewCoverFull,
  installStudioPlugin,
  uninstallStudioPlugin,
  type StudioBatchCaptureProgress,
  type StudioPluginStatus,
  type StudioPreviewCoverEntry,
} from "../api/studioPreview";
import { l } from "../i18n";
import UiIcon from "./UiIcon.vue";

const props = defineProps<{
  /** 仅在外观预览页可见时低频轮询插件心跳，避免后台空转。 */
  active: boolean;
  gameDirKey?: string | null;
  mods: InstalledModSummary[];
  studioCovers: Record<string, StudioPreviewCoverEntry>;
  batchProgress: StudioBatchCaptureProgress | null;
  capturingModId: string;
  settleDelayMs: number;
  isLaunchingGame: boolean;
  /** 最近一次拍摄或批量补拍的报错信息（如不在选档界面被拦截）。 */
  captureError?: string;
}>();

const emit = defineEmits<{
  openCover: [mod: InstalledModSummary];
  updateSettleDelay: [ms: number];
  startBatchUncaptured: [];
  cancelBatchCapture: [];
  launchGame: [];
}>();

const pluginStatus = ref<StudioPluginStatus | null>(null);
const pluginBusy = ref(false);
const pluginMessage = ref("");
const pluginError = ref("");
const filterMode = ref<"all" | "enabled">("all");
const showBatchGuideModal = ref(false);

/** 按需懒加载的高清 540px 立绘缓存（key = `${modId}:${capturedAtMs}`），让大尺寸画廊卡片清晰锐利。 */
const hdCoverUrls = reactive<Record<string, string>>({});
const loadingHdKeys = new Set<string>();
let pollTimer: number | null = null;
let intersectionObserver: IntersectionObserver | null = null;

function isArmorCaptureEligible(mod: InstalledModSummary) {
  return (
    mod.originalModelReplacements.some(
      (rep) => rep.modelKind === "armor" && rep.modelId.toLowerCase().startsWith("pl"),
    ) &&
    mod.files.some((f) => {
      const p = f.deployRelativePath.replace(/\\/g, "/").toLowerCase();
      return (p.includes("pl/f_equip/pl") || p.includes("pl/m_equip/pl")) && p.endsWith(".mod3");
    })
  );
}

const armorMods = computed(() => props.mods.filter(isArmorCaptureEligible));
const uncapturedArmorMods = computed(() =>
  armorMods.value.filter((mod) => !props.studioCovers[mod.id]),
);

const coveredMods = computed(() =>
  props.mods
    .filter((mod) => Boolean(props.studioCovers[mod.id]))
    .sort((a, b) => {
      const ta = props.studioCovers[a.id]?.capturedAtMs ?? 0;
      const tb = props.studioCovers[b.id]?.capturedAtMs ?? 0;
      return tb - ta;
    }),
);

const displayedGalleryMods = computed(() =>
  filterMode.value === "enabled"
    ? coveredMods.value.filter((mod) => mod.enabled)
    : coveredMods.value,
);

const enabledCoveredCount = computed(
  () => coveredMods.value.filter((mod) => mod.enabled).length,
);

const batchRunning = computed(() => Boolean(props.batchProgress?.running));
const batchPercent = computed(() => {
  const p = props.batchProgress;
  if (!p || p.total <= 0) return 0;
  return Math.min(100, Math.round((p.completed / p.total) * 100));
});

/** MHW 15.20 标题「选择保存资料」选档界面的专属 ActionController 动作编号。 */
const SAVE_SELECT_ACTION_SET = 1;
const SAVE_SELECT_ACTION_ID = 658;

const isSaveSelectActionReady = computed(() => {
  const live = pluginStatus.value?.liveStatus;
  if (!live || !live.playerFound) return false;
  return (
    live.currentActionSet === SAVE_SELECT_ACTION_SET &&
    live.currentActionId === SAVE_SELECT_ACTION_ID
  );
});

const statusBadge = computed<{ label: string; tone: "neutral" | "warn" | "ok" | "error" }>(() => {
  const s = pluginStatus.value;
  if (!s || !s.gameDirValid) {
    return { label: l("请先在设置中配置游戏目录", "Set game directory in Settings first"), tone: "neutral" };
  }
  if (!s.pluginInstalled) {
    return { label: l("未安装实机插件", "Preview Plugin Not Installed"), tone: "warn" };
  }
  if (s.heartbeatFresh && s.liveStatus) {
    if (s.liveStatus.state === "unsupported_build") {
      return { label: l("游戏版本不匹配", "Unsupported Game Build"), tone: "error" };
    }
    if (!s.liveStatus.playerFound) {
      return {
        label: l("游戏已连接 · 请进入选档界面（右侧显示人物）", "Connected · Enter Save Select (character on right)"),
        tone: "warn",
      };
    }
    if (s.liveStatus.currentActionSet < 0 || s.liveStatus.currentActionId < 0) {
      return {
        label: l("动作状态未就绪 · 请更新插件并停留选档界面", "State not ready · Update plugin and stay on Save Select"),
        tone: "warn",
      };
    }
    if (!isSaveSelectActionReady.value) {
      return {
        label: l("当前位于游戏内 · 请退回选档界面（右侧显示人物）", "In-game · Return to Save Select (character on right)"),
        tone: "warn",
      };
    }
    if (!s.saveSelectScreenVerified) {
      return {
        label: l("未检测到右侧人物 · 请点击「开始游戏」进入选档界面", "Character not visible · Click Start Game to enter Save Select"),
        tone: "warn",
      };
    }
    return { label: l("MHW 选档界面已就绪 · 可拍摄", "Save Select Ready · Ready to Capture"), tone: "ok" };
  }
  if (!s.pluginUpToDate) {
    return { label: l("插件有新版本可更新", "Plugin Update Available"), tone: "warn" };
  }
  return { label: l("已安装 · 等待启动 MHW", "Installed · Waiting for MHW"), tone: "neutral" };
});

const isEngineReadyToShoot = computed(() =>
  Boolean(
    pluginStatus.value?.pluginInstalled &&
      pluginStatus.value.heartbeatFresh &&
      pluginStatus.value.liveStatus?.state !== "unsupported_build" &&
      isSaveSelectActionReady.value &&
      pluginStatus.value.saveSelectScreenVerified,
  ),
);

const saveSelectStepStatusText = computed(() => {
  const s = pluginStatus.value;
  if (isEngineReadyToShoot.value) return l("已就绪", "Ready");
  if (s?.heartbeatFresh && s.liveStatus?.playerFound) {
    if (!isSaveSelectActionReady.value) {
      return l("当前在游戏内，请先退回选档界面", "Currently in-game; return to Save Select");
    }
    if (!s.saveSelectScreenVerified) {
      return l("尚未看到右侧人物，请点击「开始游戏」进入选档界面", "Character not visible yet; click Start Game to open Save Select");
    }
  }
  return l("未检测到选档界面", "Save Select not detected");
});

function formatDurationRange(minSeconds: number, maxSeconds: number): string {
  const fmt = (sec: number) => {
    const rounded = Math.max(1, Math.round(sec));
    if (rounded < 60) return l(`${rounded} 秒`, `${rounded}s`);
    const mins = Math.floor(rounded / 60);
    const rem = rounded % 60;
    return rem > 0 ? l(`${mins} 分 ${rem} 秒`, `${mins}m ${rem}s`) : l(`${mins} 分钟`, `${mins}m`);
  };
  return l(`约 ${fmt(minSeconds)} ~ ${fmt(maxSeconds)}`, `~${fmt(minSeconds)} – ${fmt(maxSeconds)}`);
}

/** 按待补拍防具数量与当前稳定延迟动态估算总耗时。 */
const estimatedBatchDurationText = computed(() => {
  const count = uncapturedArmorMods.value.length;
  if (count <= 0) return l("无需补拍", "None needed");
  const minPerModSec = (props.settleDelayMs + 950) / 1000;
  const maxPerModSec = (props.settleDelayMs + 1750) / 1000;
  return formatDurationRange(count * minPerModSec, count * maxPerModSec);
});

function coverCacheKey(modId: string): string {
  const ts = props.studioCovers[modId]?.capturedAtMs ?? 0;
  return `${modId}:${ts}`;
}

function galleryImageSrc(modId: string): string {
  const key = coverCacheKey(modId);
  return hdCoverUrls[key] || props.studioCovers[modId]?.thumbDataUrl || "";
}

async function ensureHdCoverLoaded(modId: string) {
  const cover = props.studioCovers[modId];
  if (!cover) return;
  const key = coverCacheKey(modId);
  if (hdCoverUrls[key] || loadingHdKeys.has(key)) return;
  loadingHdKeys.add(key);
  try {
    const full = await getStudioPreviewCoverFull(modId);
    hdCoverUrls[key] = full.fullDataUrl;
  } catch {
    // 失败时继续保留缩略图显示
  } finally {
    loadingHdKeys.delete(key);
  }
}

function bindLazyCard(el: Element | null, modId: string) {
  if (!el || !intersectionObserver) return;
  (el as HTMLElement).dataset.coverModId = modId;
  intersectionObserver.observe(el);
}

async function refreshPluginStatus(silent = false) {
  try {
    pluginStatus.value = await getStudioPluginStatus();
    if (!silent) {
      pluginError.value = "";
    }
  } catch (error) {
    if (!silent) {
      pluginError.value = error instanceof Error ? error.message : String(error);
    }
  }
}

async function handleInstallOrUpdatePlugin() {
  pluginBusy.value = true;
  pluginError.value = "";
  pluginMessage.value = "";
  try {
    const wasInstalled = Boolean(pluginStatus.value?.pluginInstalled);
    pluginStatus.value = await installStudioPlugin();
    pluginMessage.value = wasInstalled
      ? l("实机预览插件已更新，下次启动 MHW 生效。", "Preview plugin updated. Takes effect next time MHW launches.")
      : l("实机预览插件已安装，启动 MHW 进入选档界面即可自动连接。", "Preview plugin installed. Launch MHW to the Save Select screen to connect.");
  } catch (error) {
    pluginError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pluginBusy.value = false;
  }
}

async function handleUninstallPlugin() {
  pluginBusy.value = true;
  pluginError.value = "";
  pluginMessage.value = "";
  try {
    pluginStatus.value = await uninstallStudioPlugin();
    pluginMessage.value = l(
      "已移除 AcuMod 实机预览插件（不影响其他插件）。",
      "AcuMod preview plugin removed (other plugins are unaffected).",
    );
  } catch (error) {
    pluginError.value = error instanceof Error ? error.message : String(error);
  } finally {
    pluginBusy.value = false;
  }
}

function openBatchGuide() {
  void refreshPluginStatus(true);
  showBatchGuideModal.value = true;
}

function confirmStartBatchCapture() {
  showBatchGuideModal.value = false;
  emit("startBatchUncaptured");
}

function startPolling() {
  stopPolling();
  void refreshPluginStatus(false);
  pollTimer = window.setInterval(() => {
    if (props.active && !pluginBusy.value && !batchRunning.value) {
      void refreshPluginStatus(true);
    }
  }, 2000);
}

function stopPolling() {
  if (pollTimer !== null) {
    window.clearInterval(pollTimer);
    pollTimer = null;
  }
}

function handleKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && showBatchGuideModal.value) {
    showBatchGuideModal.value = false;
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
      void refreshPluginStatus(false);
    }
  },
);

onMounted(() => {
  intersectionObserver = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          const modId = (entry.target as HTMLElement).dataset.coverModId;
          if (modId) {
            void ensureHdCoverLoaded(modId);
          }
          intersectionObserver?.unobserve(entry.target);
        }
      }
    },
    { rootMargin: "240px 0px" },
  );
  window.addEventListener("keydown", handleKeydown);
  if (props.active) {
    startPolling();
  }
});

onBeforeUnmount(() => {
  stopPolling();
  intersectionObserver?.disconnect();
  intersectionObserver = null;
  window.removeEventListener("keydown", handleKeydown);
});
</script>

<template>
  <section class="appearance-workspace">
    <div class="appearance-studio-bar">
      <div class="studio-bar-left">
        <div class="studio-bar-status-line">
          <span class="studio-status-pill" :class="`tone-${statusBadge.tone}`">
            {{ statusBadge.label }}
          </span>
          <span class="studio-cover-stats">
            {{ l("已拍摄 ", "Captured ") }}<strong>{{ coveredMods.length }}</strong> / {{ armorMods.length }}{{ l(" 套防具", " armor sets") }}
          </span>
        </div>
        <p v-if="pluginError" class="studio-inline-msg error">{{ pluginError }}</p>
        <p v-else-if="props.captureError" class="studio-inline-msg error">{{ props.captureError }}</p>
        <p v-else-if="pluginMessage" class="studio-inline-msg ok">{{ pluginMessage }}</p>
        <p
          v-else-if="pluginStatus && !pluginStatus.strackerLoaderDetected && pluginStatus.gameDirValid"
          class="studio-inline-msg warn"
        >
          {{ l("未检测到 Stracker's Loader（loader.dll），需安装后才能在游戏内自动换装拍摄。", "Stracker's Loader (loader.dll) not detected. Install it first to enable in-game auto-capture.") }}
        </p>
      </div>

      <div class="studio-bar-controls">
        <label class="delay-control" :title="l('猎人模型现身后额外等待高清贴图与布料稳定的时间', 'Wait time for HD textures and cloth physics to settle after switching armor')">
          <span>{{ l("稳定延迟", "Settle Delay") }}</span>
          <select
            :value="props.settleDelayMs"
            :disabled="batchRunning"
            @change="emit('updateSettleDelay', Number(($event.target as HTMLSelectElement).value))"
          >
            <option :value="600">{{ l("600ms（快速 SSD）", "600ms (Fast SSD)") }}</option>
            <option :value="1000">{{ l("1000ms（标准推荐）", "1000ms (Recommended)") }}</option>
            <option :value="1500">{{ l("1500ms（稳妥高清）", "1500ms (Safe HD)") }}</option>
            <option :value="2200">{{ l("2200ms（慢盘/4K大包）", "2200ms (Slow Drive / 4K)") }}</option>
          </select>
        </label>

        <button
          v-if="!pluginStatus?.pluginInstalled || !pluginStatus?.pluginUpToDate"
          type="button"
          class="bar-btn"
          :disabled="pluginBusy || !pluginStatus?.gameDirValid || !pluginStatus?.pluginBundledAvailable"
          @click="handleInstallOrUpdatePlugin"
        >
          {{
            pluginBusy
              ? l("处理中...", "Working...")
              : pluginStatus?.pluginInstalled
                ? l("更新插件", "Update Plugin")
                : l("安装预览插件", "Install Plugin")
          }}
        </button>

        <button
          v-if="pluginStatus?.pluginInstalled"
          type="button"
          class="bar-btn subtle"
          :disabled="pluginBusy || batchRunning"
          :title="l('仅卸载 AcuMod 实机预览插件，不影响其他插件', 'Uninstall only AcuMod preview plugin without affecting other plugins')"
          @click="handleUninstallPlugin"
        >
          {{ l("卸载插件", "Uninstall Plugin") }}
        </button>

        <button
          type="button"
          class="bar-btn primary"
          :disabled="batchRunning || Boolean(props.capturingModId)"
          @click="openBatchGuide"
        >
          <UiIcon v-if="batchRunning" name="loader" class="spinning-icon" />
          <UiIcon v-else name="camera" />
          <span>
            {{
              batchRunning
                ? l("补拍进行中...", "Capturing...")
                : uncapturedArmorMods.length > 0
                  ? l(`一键补拍外观预览 (${uncapturedArmorMods.length})`, `Batch Capture Covers (${uncapturedArmorMods.length})`)
                  : l("一键补拍外观预览", "Batch Capture Covers")
            }}
          </span>
        </button>
      </div>
    </div>

    <div v-if="batchRunning && props.batchProgress" class="appearance-batch-progress">
      <div class="progress-head">
        <div class="progress-title">
          <UiIcon name="loader" class="spinning-icon" />
          <strong>
            {{ l(`正在自动补拍外观预览（${props.batchProgress.completed} / ${props.batchProgress.total}，${batchPercent}%）`, `Capturing appearance covers (${props.batchProgress.completed} / ${props.batchProgress.total}, ${batchPercent}%)`) }}
          </strong>
          <span v-if="props.batchProgress.currentModName" class="progress-current">
            · {{ props.batchProgress.currentModName }}
          </span>
        </div>
        <div class="progress-right">
          <span class="progress-counts">
            {{ l(`成功 ${props.batchProgress.succeeded} · 跳过 ${props.batchProgress.skipped} · 失败 ${props.batchProgress.failed}`, `Done ${props.batchProgress.succeeded} · Skipped ${props.batchProgress.skipped} · Failed ${props.batchProgress.failed}`) }}
          </span>
          <button
            type="button"
            class="cancel-batch-btn"
            @click="emit('cancelBatchCapture')"
          >
            {{ l("中止并回滚", "Stop & Restore") }}
          </button>
        </div>
      </div>
      <div class="progress-track">
        <div class="progress-fill" :style="{ width: `${batchPercent}%` }"></div>
      </div>
      <p v-if="props.batchProgress.lastError" class="progress-error">
        {{ props.batchProgress.lastError }}
      </p>
    </div>

    <div class="gallery-filter-bar">
      <div class="gallery-filter-tabs" role="tablist" :aria-label="l('外观筛选', 'Gallery filter')">
        <button
          type="button"
          role="tab"
          class="filter-tab"
          :class="{ active: filterMode === 'all' }"
          :aria-selected="filterMode === 'all'"
          @click="filterMode = 'all'"
        >
          {{ l("全部外观", "All Covers") }} ({{ coveredMods.length }})
        </button>
        <button
          type="button"
          role="tab"
          class="filter-tab"
          :class="{ active: filterMode === 'enabled' }"
          :aria-selected="filterMode === 'enabled'"
          @click="filterMode = 'enabled'"
        >
          {{ l("已启用", "Enabled") }} ({{ enabledCoveredCount }})
        </button>
      </div>
      <span class="gallery-tip">{{ l("点击任意封面可查看大图并快捷启用 / 禁用", "Click any cover to zoom in and quickly enable or disable") }}</span>
    </div>

    <div v-if="displayedGalleryMods.length" class="appearance-gallery-scroll">
      <div class="appearance-gallery-grid">
        <button
          v-for="mod in displayedGalleryMods"
          :key="mod.id"
          :ref="(el) => bindLazyCard(el as Element | null, mod.id)"
          type="button"
          class="gallery-poster-card"
          :class="{ 'is-enabled': mod.enabled }"
          :aria-label="l(`查看外观：${mod.name}`, `View cover: ${mod.name}`)"
          @click="emit('openCover', mod)"
        >
          <img
            :src="galleryImageSrc(mod.id)"
            :alt="mod.name"
            class="gallery-poster-img"
            loading="lazy"
          />
          <span
            v-if="mod.enabled"
            class="gallery-enabled-badge"
            :title="l('已启用', 'Enabled')"
            :aria-label="l('已启用', 'Enabled')"
          ></span>
        </button>
      </div>
    </div>

    <div v-else class="appearance-empty">
      <UiIcon name="gallery" class="appearance-empty-icon" />
      <p v-if="filterMode === 'enabled' && coveredMods.length">
        {{ l("当前已启用的防具 MOD 中暂无实机封面。", "None of your currently enabled armor MODs have captured covers yet.") }}
      </p>
      <p v-else>
        {{ l("还没有拍摄过防具实机外观封面。点击右上角「一键补拍外观预览」，即可在游戏选档界面全自动拍摄。", "No armor covers captured yet. Click 'Batch Capture Covers' above to auto-capture on MHW's Save Select screen.") }}
      </p>
      <button
        v-if="uncapturedArmorMods.length"
        type="button"
        class="bar-btn primary"
        :disabled="batchRunning"
        @click="openBatchGuide"
      >
        <UiIcon name="camera" />
        <span>{{ l(`开始一键补拍 (${uncapturedArmorMods.length} 套防具)`, `Start Batch Capture (${uncapturedArmorMods.length} sets)`) }}</span>
      </button>
    </div>

    <Teleport to="body">
      <div
        v-if="showBatchGuideModal"
        class="guide-backdrop"
        role="dialog"
        aria-modal="true"
        :aria-label="l('一键补拍外观预览说明', 'Batch Cover Capture Guide')"
        @click.self="showBatchGuideModal = false"
      >
        <div class="guide-modal">
          <header class="guide-header">
            <div>
              <h3>{{ l("一键补拍外观预览", "Batch Capture Appearance Covers") }}</h3>
              <p>{{ l("开始前请先确认以下准备步骤与预计耗时", "Review the preparation steps and estimated time before starting") }}</p>
            </div>
            <button
              type="button"
              class="guide-close-btn"
              :aria-label="l('关闭说明弹窗', 'Close guide')"
              @click="showBatchGuideModal = false"
            >
              <UiIcon name="close" />
            </button>
          </header>

          <div class="guide-body">
            <div class="guide-estimate-card">
              <div>
                <span>{{ l("待补拍防具", "Armor Sets to Capture") }}</span>
                <strong>{{ l(`${uncapturedArmorMods.length} 套`, `${uncapturedArmorMods.length} sets`) }}</strong>
                <small>{{ l(`已有封面的 ${armorMods.length - uncapturedArmorMods.length} 套将自动跳过`, `${armorMods.length - uncapturedArmorMods.length} already captured will be skipped`) }}</small>
              </div>
              <div>
                <span>{{ l("预计花费时间", "Estimated Time") }}</span>
                <strong>{{ estimatedBatchDurationText }}</strong>
                <small>{{ l(`基于当前 ${props.settleDelayMs}ms 稳定延迟估算，视硬盘读取速度略有浮动`, `Estimated with ${props.settleDelayMs}ms settle delay; varies slightly by disk speed`) }}</small>
              </div>
            </div>

            <section class="guide-section">
              <h4>{{ l("开始前需要你完成", "Before You Start") }}</h4>
              <ol class="guide-list">
                <li>
                  {{ l("安装实机预览插件（", "Install the preview plugin (") }}{{
                    pluginStatus?.pluginInstalled
                      ? pluginStatus.pluginUpToDate
                        ? l("已就绪", "Ready")
                        : l("有新版可更新", "Update available")
                      : l("未安装", "Not installed")
                  }}{{ l("）。", ").") }}
                </li>
                <li>
                  {{ l(`打开 MHW，点击「开始游戏」并停留在「选择保存资料」选档界面（即左侧显示存档列表、屏幕右侧清晰显示猎人人物的界面，${saveSelectStepStatusText}）。`, `Launch MHW, click Start Game, and stay on the Select Save Data screen (save list on the left, your hunter clearly visible on the right — ${saveSelectStepStatusText}).`) }}
                </li>
                <li>{{ l("保持游戏窗口不要最小化，拍摄期间不要操作游戏界面。", "Keep the game window unminimized and avoid interacting with the game while capturing.") }}</li>
              </ol>
            </section>

            <section class="guide-section">
              <h4>{{ l("程序将自动执行", "What Acumod Does Automatically") }}</h4>
              <p class="guide-summary">
                {{ l("程序会自动锁定角色正面站姿，逐套切换未拍防具并截取立绘封面。完成后（或中途点击「中止并回滚」）会自动清理临时文件并还原你原本的外观，全程不修改游戏存档。", "Acumod locks the hunter's front pose, swaps each uncaptured armor set in memory, and saves clean portrait covers. When finished (or stopped), it restores your original look without touching your save files.") }}
              </p>
            </section>

            <p v-if="!uncapturedArmorMods.length" class="guide-notice ok">
              {{ l("当前所有防具 MOD 均已拍摄实机封面，无需补拍。", "All armor MODs already have captured covers.") }}
            </p>
            <p v-else-if="!isEngineReadyToShoot" class="guide-notice warn">
              {{
                pluginStatus?.saveSelectBlockReason ||
                l(
                  `${statusBadge.label}。请确认已进入「选择保存资料」界面（屏幕右侧显示人物）且关闭游戏内弹窗后再开始。`,
                  `${statusBadge.label}. Please make sure you are on the Select Save Data screen with your hunter visible on the right and no popups open.`,
                )
              }}
            </p>
          </div>

          <footer class="guide-footer">
            <button
              type="button"
              class="bar-btn guide-launch-btn"
              :disabled="props.isLaunchingGame"
              :title="l('通过 Steam 启动怪物猎人：世界', 'Launch Monster Hunter: World via Steam')"
              @click="emit('launchGame')"
            >
              <UiIcon name="play" />
              <span>{{ props.isLaunchingGame ? l("正在启动游戏...", "Launching Game...") : l("打开游戏", "Launch Game") }}</span>
            </button>
            <button type="button" class="bar-btn subtle" @click="showBatchGuideModal = false">
              {{ l("取消", "Cancel") }}
            </button>
            <button
              type="button"
              class="bar-btn primary"
              :disabled="!uncapturedArmorMods.length || !isEngineReadyToShoot || batchRunning"
              @click="confirmStartBatchCapture"
            >
              <UiIcon name="camera" />
              <span>{{ l(`开始一键补拍（${uncapturedArmorMods.length} 套）`, `Start Capture (${uncapturedArmorMods.length} sets)`) }}</span>
            </button>
          </footer>
        </div>
      </div>
    </Teleport>
  </section>
</template>

<style scoped>
.appearance-workspace {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  gap: 12px;
  background: var(--ui-canvas);
  color: var(--ui-text);
}

.appearance-studio-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
  flex-wrap: wrap;
  padding: 12px 16px;
  border: 1px solid var(--ui-border);
  border-radius: 10px;
  background: var(--ui-surface);
}

.studio-bar-left {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.studio-bar-status-line {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.studio-status-pill {
  padding: 3px 9px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
}

.studio-status-pill.tone-ok {
  background: var(--ui-green-soft);
  color: var(--ui-green);
  border: 1px solid rgba(154, 101, 72, 0.32);
}

.studio-status-pill.tone-warn {
  background: var(--ui-yellow-soft);
  color: var(--ui-yellow);
  border: 1px solid rgba(168, 120, 45, 0.32);
}

.studio-status-pill.tone-error {
  background: var(--ui-red-soft);
  color: var(--ui-red);
  border: 1px solid rgba(186, 91, 81, 0.32);
}

.studio-status-pill.tone-neutral {
  background: #efede7;
  color: var(--ui-muted);
  border: 1px solid var(--ui-border);
}

.studio-cover-stats {
  font-size: 12.5px;
  color: var(--ui-muted);
}

.studio-cover-stats strong {
  color: var(--ui-text);
}

.studio-inline-msg {
  margin: 0;
  font-size: 12px;
}

.studio-inline-msg.ok {
  color: var(--ui-green);
}

.studio-inline-msg.warn {
  color: var(--ui-yellow);
}

.studio-inline-msg.error {
  color: var(--ui-red);
}

.studio-bar-controls {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.delay-control {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--ui-muted);
}

.delay-control select {
  padding: 5px 8px;
  border-radius: var(--ui-radius);
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text);
  font-size: 12px;
}

.bar-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  border-radius: var(--ui-radius);
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text-soft);
  font: inherit;
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}

.bar-btn:hover:not(:disabled) {
  background: var(--ui-surface-hover);
  color: var(--ui-text);
}

.bar-btn.primary {
  background: var(--ui-accent) !important;
  border-color: var(--ui-accent) !important;
  color: #ffffff !important;
}

.bar-btn.primary:hover:not(:disabled) {
  background: var(--ui-accent-hover) !important;
  border-color: var(--ui-accent-hover) !important;
  color: #ffffff !important;
}

.bar-btn.subtle {
  color: var(--ui-muted);
}

.bar-btn:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.appearance-batch-progress {
  padding: 10px 14px;
  border: 1px solid rgba(217, 119, 87, 0.35);
  border-radius: 9px;
  background: var(--ui-surface);
  color: var(--ui-text);
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.progress-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.progress-title {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12.5px;
  color: var(--ui-text);
  min-width: 0;
}

.progress-current {
  color: var(--ui-accent);
  max-width: 340px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.progress-right {
  display: flex;
  align-items: center;
  gap: 10px;
}

.progress-counts {
  font-size: 12px;
  color: var(--ui-muted);
}

.cancel-batch-btn {
  padding: 4px 10px;
  border-radius: var(--ui-radius);
  border: 1px solid rgba(186, 91, 81, 0.4) !important;
  background: var(--ui-red-soft) !important;
  color: var(--ui-red) !important;
  font-size: 12px;
  cursor: pointer;
}

.cancel-batch-btn:hover {
  background: rgba(186, 91, 81, 0.18) !important;
}

.progress-track {
  height: 6px;
  border-radius: 999px;
  background: #e7e4dc;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--ui-accent), #e38c6e);
  transition: width 0.25s ease;
}

.progress-error {
  margin: 0;
  font-size: 11.5px;
  color: var(--ui-red);
}

.gallery-filter-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.gallery-filter-tabs {
  display: inline-flex;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--ui-border-strong);
  border-radius: var(--ui-radius);
  background: #ece9e1;
}

.filter-tab {
  padding: 4px 11px;
  border: 1px solid transparent !important;
  border-radius: 4px;
  background: transparent !important;
  color: var(--ui-muted) !important;
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
}

.filter-tab:hover {
  color: var(--ui-text) !important;
  background: rgba(255, 255, 255, 0.55) !important;
}

.filter-tab.active {
  border-color: var(--ui-border) !important;
  background: var(--ui-surface) !important;
  color: var(--ui-text) !important;
  font-weight: 600;
  box-shadow: 0 1px 2px rgba(45, 42, 38, 0.08);
}

.gallery-tip {
  font-size: 12px;
  color: var(--ui-dim);
}

.appearance-gallery-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 2px 24px;
}

.appearance-gallery-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
  gap: 18px;
}

.gallery-poster-card {
  position: relative;
  width: 100%;
  aspect-ratio: 2 / 3;
  padding: 0;
  border: 1px solid var(--ui-border) !important;
  border-radius: 10px;
  background: #141312 !important;
  overflow: hidden;
  cursor: pointer;
  box-shadow: 0 2px 8px rgba(45, 42, 38, 0.08);
  transition: transform 0.16s ease, border-color 0.16s ease, box-shadow 0.16s ease;
}

.gallery-poster-card:hover,
.gallery-poster-card:focus-visible {
  transform: translateY(-3px);
  border-color: var(--ui-accent) !important;
  box-shadow: 0 12px 26px rgba(45, 42, 38, 0.18);
}

.gallery-poster-card.is-enabled {
  border-color: rgba(154, 101, 72, 0.65) !important;
}

.gallery-poster-img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.gallery-enabled-badge {
  position: absolute;
  top: 10px;
  right: 10px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--ui-accent);
  box-shadow: 0 0 0 3px rgba(255, 255, 255, 0.9);
}

.appearance-empty {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 36px 20px;
  border: 1px dashed var(--ui-border-strong);
  border-radius: 12px;
  background: var(--ui-surface-raised);
  color: var(--ui-muted);
  text-align: center;
}

.appearance-empty-icon {
  width: 40px;
  height: 40px;
  color: var(--ui-dim);
  opacity: 0.7;
}

.appearance-empty p {
  margin: 0;
  max-width: 460px;
  font-size: 13px;
  line-height: 1.6;
}

.guide-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1220;
  background: rgba(45, 42, 38, 0.45);
  backdrop-filter: blur(5px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.guide-modal {
  width: min(620px, 94vw);
  max-height: 90vh;
  background: var(--ui-surface);
  color: var(--ui-text);
  border: 1px solid var(--ui-border);
  border-radius: 12px;
  box-shadow: 0 22px 58px rgba(45, 42, 38, 0.22);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.guide-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 18px 12px;
  background: var(--ui-surface-raised);
  border-bottom: 1px solid var(--ui-border);
}

.guide-header h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 640;
  color: var(--ui-text);
}

.guide-header p {
  margin: 4px 0 0;
  font-size: 12.5px;
  color: var(--ui-muted);
}

.guide-close-btn {
  border: 1px solid var(--ui-border-strong);
  background: var(--ui-surface);
  color: var(--ui-text-soft);
  width: 30px;
  height: 30px;
  border-radius: var(--ui-radius);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.guide-close-btn:hover {
  background: var(--ui-surface-hover);
  color: var(--ui-text);
}

.guide-body {
  padding: 16px 18px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  overflow-y: auto;
  background: var(--ui-surface);
}

.guide-estimate-card {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  padding: 12px 14px;
  border-radius: 10px;
  background: var(--ui-accent-soft);
  border: 1px solid rgba(217, 119, 87, 0.28);
}

.guide-estimate-card > div {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.guide-estimate-card span {
  font-size: 11.5px;
  color: #9a4b32;
  font-weight: 600;
}

.guide-estimate-card strong {
  font-size: 16px;
  color: var(--ui-text);
}

.guide-estimate-card small {
  font-size: 11.5px;
  color: var(--ui-muted);
}

.guide-section h4 {
  margin: 0 0 8px;
  font-size: 13.5px;
  color: var(--ui-text);
}

.guide-list {
  margin: 0;
  padding-left: 18px;
  display: grid;
  gap: 8px;
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--ui-text-soft);
}

.guide-list strong {
  color: var(--ui-text);
}

.guide-summary {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.65;
  color: var(--ui-text-soft);
}

.guide-notice {
  margin: 0;
  padding: 9px 12px;
  border-radius: 8px;
  font-size: 12.5px;
}

.guide-notice.ok {
  background: var(--ui-green-soft);
  color: var(--ui-green);
  border: 1px solid rgba(154, 101, 72, 0.3);
}

.guide-notice.warn {
  background: var(--ui-yellow-soft);
  color: var(--ui-yellow);
  border: 1px solid rgba(168, 120, 45, 0.3);
}

.guide-footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 18px;
  background: var(--ui-surface-raised);
  border-top: 1px solid var(--ui-border);
}

.guide-launch-btn {
  margin-right: auto;
}

.spinning-icon {
  animation: gallery-spin 0.9s linear infinite;
}

@keyframes gallery-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 640px) {
  .guide-estimate-card {
    grid-template-columns: 1fr;
  }
}
</style>
