<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import type {
  InstalledModSummary,
  ModConflictFileEntry,
  ModConflictReport,
  ModelReplacement,
} from "../api/modLibrary";
import type { StudioPreviewCoverEntry } from "../api/studioPreview";
import { armorTargetDisplayLabel } from "../domain/armorLabels";
import { localizeGameText, type GameTextLanguage } from "../domain/gameText";
import { l, localizeDomainTerm } from "../i18n";
import UiIcon from "./UiIcon.vue";

const props = defineProps<{
  conflictReport: ModConflictReport | null;
  mods: InstalledModSummary[];
  studioCovers: Record<string, StudioPreviewCoverEntry>;
  gameTextLanguage: GameTextLanguage;
  isApplying: boolean;
  busyGlobal: boolean;
  errorMessage: string;
  statusMessage: string;
}>();

const emit = defineEmits<{
  applyOrder: [modOrder: string[]];
  manageRemap: [mod: InstalledModSummary];
}>();

interface ConflictLocationInfo {
  key: string;
  label: string;
  shortLabel: string;
}

interface ResolvedConflictFile {
  deployRelativePath: string;
  location: ConflictLocationInfo;
  participantModIds: string[];
  /** 在当前草稿优先级下的预测胜出 MOD ID。 */
  winnerModId: string;
  /** 后端当前已持久化的胜出 MOD ID，用于统计本次调整实际需要覆写的文件数。 */
  persistedWinnerModId: string;
}

interface ConflictModRowStats {
  modId: string;
  rank: number;
  name: string;
  mod: InstalledModSummary | null;
  /** 该 MOD 自身包含的总文件数（含未冲突文件），用于准确区分“部分被覆盖”与“完全被覆盖”。 */
  modTotalFiles: number;
  /** 实际仍正常生效的文件数（未冲突文件 + 冲突中胜出的文件）。 */
  activeModFiles: number;
  /** 涉及冲突的文件数。 */
  totalFiles: number;
  wonFiles: number;
  lostFiles: number;
  status: "allWon" | "partial" | "allLost";
  competitorIds: string[];
  locationTags: string[];
}

interface CompetitorSummary {
  modId: string;
  name: string;
  rank: number;
  sharedFiles: number;
  /** 对方排名是否高于当前选中的 MOD（高于则压制当前 MOD）。 */
  overridesSelected: boolean;
  wonBySelected: number;
  wonByCompetitor: number;
}

interface SelectedLocationGroup {
  key: string;
  label: string;
  files: ResolvedConflictFile[];
  wonCount: number;
  lostCount: number;
  /** 若所有文件均由同一个非选中 MOD 覆盖，记录该主要覆盖者名称便于直白展示。 */
  singleOverrideWinnerName: string | null;
}

function armorPartLabel(partRaw: string): string {
  switch (partRaw) {
    case "helm":
    case "head":
      return l("头部", "Head");
    case "body":
      return l("身体", "Chest");
    case "arm":
      return l("腕部", "Arms");
    case "wst":
      return l("腰部", "Waist");
    case "leg":
      return l("腿部", "Legs");
    default:
      return "";
  }
}

const draftOrder = ref<string[]>([]);
const selectedModId = ref("");
const searchQuery = ref("");
const statusFilter = ref<"all" | "overridden">("all");
const focusCompetitorsOnly = ref(false);
const draggingModId = ref("");
const dragOverModId = ref("");
const dragOverPosition = ref<"before" | "after">("before");
const priorityListEl = ref<HTMLElement | null>(null);

/** Tauri 2 Windows WebView2 下原生 HTML5 draggable 会被系统文件拖放拦截，因此使用 Pointer Events 实现跟手拖拽排序。 */
interface PointerDragSession {
  sourceModId: string;
  pointerId: number;
  startX: number;
  startY: number;
  started: boolean;
}
let pointerDrag: PointerDragSession | null = null;
let suppressRowClickUntil = 0;

function localize(value: string) {
  return localizeGameText(value, props.gameTextLanguage);
}

const modsById = computed<Map<string, InstalledModSummary>>(() => {
  const map = new Map<string, InstalledModSummary>();
  for (const mod of props.mods) {
    map.set(mod.id, mod);
  }
  return map;
});

function modDisplayName(modId: string) {
  return modsById.value.get(modId)?.name ?? modId;
}

/** 后端已持久化的全局冲突顺序（若旧快照缺少该字段则按冲突组顺序回退）。 */
const persistedOrder = computed<string[]>(() => {
  const report = props.conflictReport;
  if (!report) return [];
  if (report.globalPriorityOrder?.length) {
    return [...report.globalPriorityOrder];
  }
  const seen = new Set<string>();
  const fallback: string[] = [];
  for (const group of report.groups) {
    for (const participant of group.participants) {
      if (!seen.has(participant.modId)) {
        seen.add(participant.modId);
        fallback.push(participant.modId);
      }
    }
  }
  return fallback;
});

const rawConflictFiles = computed<ModConflictFileEntry[]>(() => {
  return props.conflictReport?.conflictFileEntries ?? [];
});

watch(
  persistedOrder,
  (nextOrder) => {
    draftOrder.value = [...nextOrder];
    if (!nextOrder.length) {
      selectedModId.value = "";
      focusCompetitorsOnly.value = false;
      return;
    }
    if (!nextOrder.includes(selectedModId.value)) {
      selectedModId.value = nextOrder[0];
    }
  },
  { immediate: true },
);

const hasUnsavedChanges = computed(() => {
  const persisted = persistedOrder.value;
  const draft = draftOrder.value;
  if (persisted.length !== draft.length) return true;
  for (let i = 0; i < draft.length; i += 1) {
    if (draft[i] !== persisted[i]) return true;
  }
  return false;
});

const rankMap = computed<Map<string, number>>(() => {
  const map = new Map<string, number>();
  draftOrder.value.forEach((modId, index) => {
    map.set(modId, index);
  });
  return map;
});

/** 为所有冲突参与 MOD 建立「文件路径 -> 识别到的模型替换目标」索引，便于精准翻译冲突位置。 */
const replacementLookup = computed(() => {
  const byFile = new Map<string, ModelReplacement>();
  const byArmorPl = new Map<string, ModelReplacement>();
  const byWeaponId = new Map<string, ModelReplacement>();

  for (const modId of draftOrder.value) {
    const mod = modsById.value.get(modId);
    if (!mod) continue;
    for (const rep of mod.modelReplacements) {
      const modelIdLower = rep.modelId.toLowerCase();
      if (rep.modelKind === "armor" && !byArmorPl.has(modelIdLower)) {
        byArmorPl.set(modelIdLower, rep);
      } else if (rep.modelKind === "weapon" && !byWeaponId.has(modelIdLower)) {
        byWeaponId.set(modelIdLower, rep);
      }
      for (const matched of rep.matchedFiles) {
        const key = normalizePathKey(matched);
        if (!byFile.has(key)) {
          byFile.set(key, rep);
        }
      }
    }
  }
  return { byFile, byArmorPl, byWeaponId };
});

function normalizePathKey(path: string): string {
  return path.replace(/\\/g, "/").replace(/^nativepc\//i, "").toLowerCase();
}

/** 将一条游戏相对路径解析为玩家易懂的中文冲突位置标签。 */
function resolveConflictLocation(deployRelativePath: string): ConflictLocationInfo {
  const normalized = deployRelativePath.replace(/\\/g, "/");
  const withoutNative = normalized.replace(/^nativePC\//i, "");
  const lower = withoutNative.toLowerCase();
  const { byFile, byArmorPl, byWeaponId } = replacementLookup.value;

  // 1. 防具槽位与具体部位（pl/f_equip/plXXX_YYYY/<part>/...）
  const armorMatch = lower.match(/^pl\/(f_equip|m_equip)\/(pl\d{3}_\d{4})(?:\/([^/]+))?/);
  if (armorMatch) {
    const plId = armorMatch[2];
    const partRaw = armorMatch[3] ?? "";
    const partLabel = armorPartLabel(partRaw);
    const rep = byFile.get(lower) ?? byArmorPl.get(plId);
    const setLabel = rep
      ? armorTargetDisplayLabel(rep.displayNames, rep.modelId, localize)
      : plId;
    const baseLabel = setLabel === plId ? plId : `${setLabel} (${plId})`;
    return {
      key: `armor:${plId}:${partRaw || "all"}`,
      label: partLabel
        ? `${l("防具", "Armor")} · ${baseLabel} · ${partLabel}`
        : `${l("防具", "Armor")} · ${baseLabel}`,
      shortLabel: partLabel ? `${setLabel} · ${partLabel}` : setLabel,
    };
  }

  // 2. 防具自定义贴图共享目录（pl/f_equip/<CustomFolder>/...）
  const customEquipMatch = withoutNative.match(/^pl\/(f_equip|m_equip)\/([^/]+)/i);
  if (customEquipMatch) {
    const folder = customEquipMatch[2];
    return {
      key: `equip-shared:${customEquipMatch[1].toLowerCase()}:${folder.toLowerCase()}`,
      label: `${l("防具共享资源", "Shared Armor Asset")} · ${folder}`,
      shortLabel: `${l("防具共享", "Armor Shared")} · ${folder}`,
    };
  }

  // 3. 武器槽位（wp/<type>/<modelId>/...）
  const weaponMatch = lower.match(/^wp\/([^/]+)\/([^/]+)/);
  if (weaponMatch) {
    const weaponType = weaponMatch[1];
    const weaponId = weaponMatch[2];
    const rep = byFile.get(lower) ?? byWeaponId.get(weaponId);
    if (rep) {
      const subKind = localizeDomainTerm(localize(rep.subKind || weaponType));
      const display = rep.displayNames[0] ? localize(rep.displayNames[0]) : rep.modelId;
      return {
        key: `weapon:${weaponId}`,
        label: `${l("武器", "Weapon")} · ${subKind} · ${display} (${rep.modelId})`,
        shortLabel: `${subKind} · ${display}`,
      };
    }
    return {
      key: `weapon:${weaponType}:${weaponId}`,
      label: `${l("武器", "Weapon")} · ${weaponType} / ${weaponId}`,
      shortLabel: `${l("武器", "Weapon")} · ${weaponId}`,
    };
  }

  // 4. 其它由 model_recognition 命中的路径（如艾露猫、挂饰、NPC 等）
  const matchedRep = byFile.get(lower);
  if (matchedRep) {
    const display = matchedRep.displayNames[0]
      ? localize(matchedRep.displayNames[0])
      : matchedRep.modelId;
    const kindText = matchedRep.subKind
      ? localizeDomainTerm(localize(matchedRep.subKind))
      : localizeDomainTerm(matchedRep.modelKind);
    return {
      key: `model:${matchedRep.modelKind}:${matchedRep.modelId.toLowerCase()}`,
      label: `${kindText} · ${display} (${matchedRep.modelId})`,
      shortLabel: `${kindText} · ${display}`,
    };
  }

  // 5. 常见 MHW 非模型目录语义归类
  const segments = withoutNative.split("/").filter(Boolean);
  const top = (segments[0] ?? "").toLowerCase();
  const second = segments[1] ?? "";
  if (top === "vfx") {
    return {
      key: `vfx:${second.toLowerCase()}`,
      label: second ? `${l("特效", "VFX")} · vfx/${second}` : `${l("特效", "VFX")} · vfx`,
      shortLabel: second ? `${l("特效", "VFX")} · ${second}` : l("特效", "VFX"),
    };
  }
  if (top === "common") {
    return {
      key: `common:${second.toLowerCase()}`,
      label: second ? `${l("通用数据", "Common Data")} · common/${second}` : `${l("通用数据", "Common Data")} · common`,
      shortLabel: second ? `${l("通用", "Common")} · ${second}` : l("通用数据", "Common Data"),
    };
  }
  if (top === "ui") {
    return {
      key: `ui:${second.toLowerCase()}`,
      label: second ? `${l("界面", "UI")} · ui/${second}` : `${l("界面", "UI")} · ui`,
      shortLabel: second ? `${l("界面", "UI")} · ${second}` : l("界面", "UI"),
    };
  }
  if (top === "sound") {
    return {
      key: `sound:${second.toLowerCase()}`,
      label: second ? `${l("音效", "Audio")} · sound/${second}` : `${l("音效", "Audio")} · sound`,
      shortLabel: second ? `${l("音效", "Audio")} · ${second}` : l("音效", "Audio"),
    };
  }
  if (top === "em") {
    return {
      key: `em:${second.toLowerCase()}`,
      label: second ? `${l("怪物", "Monster")} · em/${second}` : `${l("怪物", "Monster")} · em`,
      shortLabel: second ? `${l("怪物", "Monster")} · ${second}` : l("怪物", "Monster"),
    };
  }
  if (top === "hm") {
    return {
      key: `hm:${second.toLowerCase()}`,
      label: second ? `${l("动作", "Motion")} · hm/${second}` : `${l("动作", "Motion")} · hm`,
      shortLabel: second ? `${l("动作", "Motion")} · ${second}` : l("动作", "Motion"),
    };
  }
  if (top === "stage") {
    return {
      key: `stage:${second.toLowerCase()}`,
      label: second ? `${l("场景", "Stage")} · stage/${second}` : `${l("场景", "Stage")} · stage`,
      shortLabel: second ? `${l("场景", "Stage")} · ${second}` : l("场景", "Stage"),
    };
  }

  const fallbackDir = segments.slice(0, Math.min(2, segments.length)).join("/") || normalized;
  return {
    key: `path:${fallbackDir.toLowerCase()}`,
    label: `${l("文件目录", "Directory")} · ${fallbackDir}`,
    shortLabel: fallbackDir,
  };
}

/** 按当前草稿优先级实时计算每一条冲突文件的归属与位置。 */
const resolvedConflictFiles = computed<ResolvedConflictFile[]>(() => {
  const ranks = rankMap.value;
  return rawConflictFiles.value.map((entry) => {
    const sortedParticipants = [...entry.participantModIds].sort((a, b) => {
      const ra = ranks.get(a) ?? Number.MAX_SAFE_INTEGER;
      const rb = ranks.get(b) ?? Number.MAX_SAFE_INTEGER;
      return ra - rb || a.localeCompare(b);
    });
    return {
      deployRelativePath: entry.deployRelativePath,
      location: resolveConflictLocation(entry.deployRelativePath),
      participantModIds: sortedParticipants,
      winnerModId: sortedParticipants[0] ?? entry.winnerModId,
      persistedWinnerModId: entry.winnerModId,
    };
  });
});

/** 预测本次草稿改动将实际触发覆写的文件数量。 */
const predictedChangedFileCount = computed(() => {
  let count = 0;
  for (const file of resolvedConflictFiles.value) {
    if (file.winnerModId !== file.persistedWinnerModId) {
      count += 1;
    }
  }
  return count;
});

/** 汇总左侧全局优先级列表中每个冲突 MOD 的统计数据与冲突位置标签。 */
const modRows = computed<ConflictModRowStats[]>(() => {
  const byMod = new Map<
    string,
    {
      total: number;
      won: number;
      lost: number;
      competitors: Set<string>;
      locations: Set<string>;
    }
  >();

  for (const modId of draftOrder.value) {
    byMod.set(modId, {
      total: 0,
      won: 0,
      lost: 0,
      competitors: new Set<string>(),
      locations: new Set<string>(),
    });
  }

  for (const file of resolvedConflictFiles.value) {
    for (const modId of file.participantModIds) {
      const bucket = byMod.get(modId);
      if (!bucket) continue;
      bucket.total += 1;
      if (file.winnerModId === modId) {
        bucket.won += 1;
      } else {
        bucket.lost += 1;
      }
      bucket.locations.add(file.location.shortLabel);
      for (const otherId of file.participantModIds) {
        if (otherId !== modId) {
          bucket.competitors.add(otherId);
        }
      }
    }
  }

  return draftOrder.value.map((modId, index) => {
    const mod = modsById.value.get(modId) ?? null;
    const bucket = byMod.get(modId);
    const total = bucket?.total ?? 0;
    const won = bucket?.won ?? 0;
    const lost = bucket?.lost ?? 0;
    const modTotalFiles = Math.max(mod?.fileCount ?? mod?.files.length ?? 0, total);
    const activeModFiles = Math.max(0, modTotalFiles - lost);
    // 只有当该 MOD 自身全部文件（包括非冲突文件在内）都被更高优先级 MOD 覆盖时，才标注为“完全被覆盖”。
    const status: ConflictModRowStats["status"] =
      lost === 0
        ? "allWon"
        : modTotalFiles > 0 && activeModFiles === 0
          ? "allLost"
          : "partial";
    return {
      modId,
      rank: index + 1,
      name: modDisplayName(modId),
      mod,
      modTotalFiles,
      activeModFiles,
      totalFiles: total,
      wonFiles: won,
      lostFiles: lost,
      status,
      competitorIds: Array.from(bucket?.competitors ?? []),
      locationTags: Array.from(bucket?.locations ?? []),
    };
  });
});

const modRowById = computed<Map<string, ConflictModRowStats>>(() => {
  const map = new Map<string, ConflictModRowStats>();
  for (const row of modRows.value) {
    map.set(row.modId, row);
  }
  return map;
});

const overriddenModCount = computed(
  () => modRows.value.filter((row) => row.lostFiles > 0).length,
);

const selectedModRow = computed<ConflictModRowStats | null>(
  () => modRowById.value.get(selectedModId.value) ?? modRows.value[0] ?? null,
);

const visibleModRows = computed<ConflictModRowStats[]>(() => {
  const q = searchQuery.value.trim().toLowerCase();
  const selected = selectedModRow.value;
  const competitorSet = selected
    ? new Set<string>([selected.modId, ...selected.competitorIds])
    : null;

  return modRows.value.filter((row) => {
    if (statusFilter.value === "overridden" && row.lostFiles === 0) {
      return false;
    }
    if (focusCompetitorsOnly.value && competitorSet && !competitorSet.has(row.modId)) {
      return false;
    }
    if (q) {
      const hitName = row.name.toLowerCase().includes(q);
      const hitLoc = row.locationTags.some((tag) => tag.toLowerCase().includes(q));
      if (!hitName && !hitLoc) return false;
    }
    return true;
  });
});

const selectedModFiles = computed<ResolvedConflictFile[]>(() => {
  const selected = selectedModRow.value;
  if (!selected) return [];
  return resolvedConflictFiles.value.filter((file) =>
    file.participantModIds.includes(selected.modId),
  );
});

const selectedModCompetitors = computed<CompetitorSummary[]>(() => {
  const selected = selectedModRow.value;
  if (!selected) return [];
  const acc = new Map<string, { shared: number; wonBySelected: number; wonByCompetitor: number }>();

  for (const file of selectedModFiles.value) {
    for (const pid of file.participantModIds) {
      if (pid === selected.modId) continue;
      const cur = acc.get(pid) ?? { shared: 0, wonBySelected: 0, wonByCompetitor: 0 };
      cur.shared += 1;
      if (file.winnerModId === selected.modId) {
        cur.wonBySelected += 1;
      } else if (file.winnerModId === pid) {
        cur.wonByCompetitor += 1;
      }
      acc.set(pid, cur);
    }
  }

  return Array.from(acc.entries())
    .map(([modId, stats]) => {
      const rank = (rankMap.value.get(modId) ?? Number.MAX_SAFE_INTEGER) + 1;
      return {
        modId,
        name: modDisplayName(modId),
        rank,
        sharedFiles: stats.shared,
        overridesSelected: rank < selected.rank,
        wonBySelected: stats.wonBySelected,
        wonByCompetitor: stats.wonByCompetitor,
      };
    })
    .sort((a, b) => a.rank - b.rank);
});

const selectedLocationGroups = computed<SelectedLocationGroup[]>(() => {
  const selected = selectedModRow.value;
  if (!selected) return [];
  const grouped = new Map<string, SelectedLocationGroup>();

  for (const file of selectedModFiles.value) {
    let group = grouped.get(file.location.key);
    if (!group) {
      group = {
        key: file.location.key,
        label: file.location.label,
        files: [],
        wonCount: 0,
        lostCount: 0,
        singleOverrideWinnerName: null,
      };
      grouped.set(file.location.key, group);
    }
    group.files.push(file);
    if (file.winnerModId === selected.modId) {
      group.wonCount += 1;
    } else {
      group.lostCount += 1;
    }
  }

  const list = Array.from(grouped.values());
  for (const group of list) {
    if (group.wonCount === 0 && group.files.length > 0) {
      const winners = new Set(group.files.map((f) => f.winnerModId));
      if (winners.size === 1) {
        const onlyWinnerId = Array.from(winners)[0];
        group.singleOverrideWinnerName = modDisplayName(onlyWinnerId);
      }
    }
  }
  // 将被覆盖的冲突位置排在前面，方便第一时间定位问题。
  list.sort((a, b) => {
    if ((b.lostCount > 0) !== (a.lostCount > 0)) {
      return b.lostCount > 0 ? 1 : -1;
    }
    return b.files.length - a.files.length || a.label.localeCompare(b.label, "zh-Hans-CN");
  });
  return list;
});

const selectedModCanRemap = computed(() => {
  const mod = selectedModRow.value?.mod;
  if (!mod) return false;
  return mod.originalModelReplacements.some(
    (rep) => rep.modelKind === "armor" || rep.modelKind === "weapon",
  );
});

function moveModToIndex(modId: string, targetIndex: number) {
  const current = [...draftOrder.value];
  const fromIndex = current.indexOf(modId);
  if (fromIndex < 0) return;
  const clamped = Math.max(0, Math.min(current.length - 1, targetIndex));
  if (fromIndex === clamped) return;
  const [item] = current.splice(fromIndex, 1);
  current.splice(clamped, 0, item);
  draftOrder.value = current;
}

function moveModToTop(modId: string) {
  moveModToIndex(modId, 0);
}

/** 在当前可见列表上下文中上下移动，避免开启筛选时点上移/下移感觉没动静。 */
function moveModRelative(modId: string, delta: -1 | 1) {
  const visible = visibleModRows.value;
  const visibleIdx = visible.findIndex((row) => row.modId === modId);
  if (visibleIdx < 0) return;
  const neighbor = visible[visibleIdx + delta];
  if (!neighbor) return;
  const targetGlobalIdx = draftOrder.value.indexOf(neighbor.modId);
  if (targetGlobalIdx < 0) return;
  moveModToIndex(modId, targetGlobalIdx);
}

/** 一键将当前选中的 MOD 移到指定竞争对手正上方，立刻压过对方。 */
function moveSelectedAbove(competitorId: string) {
  const selected = selectedModRow.value;
  if (!selected || selected.modId === competitorId) return;
  const current = [...draftOrder.value];
  const fromIdx = current.indexOf(selected.modId);
  const compIdx = current.indexOf(competitorId);
  if (fromIdx < 0 || compIdx < 0 || fromIdx < compIdx) return;
  const [item] = current.splice(fromIdx, 1);
  current.splice(compIdx, 0, item);
  draftOrder.value = current;
}

function resetDraftOrder() {
  draftOrder.value = [...persistedOrder.value];
}

function handleApplyOrder() {
  if (!draftOrder.value.length || props.isApplying || props.busyGlobal) return;
  emit("applyOrder", [...draftOrder.value]);
}

function handleRowClick(modId: string) {
  if (Date.now() < suppressRowClickUntil) return;
  selectedModId.value = modId;
}

function updatePointerDragTarget(clientX: number, clientY: number) {
  if (!pointerDrag) return;
  const listEl = priorityListEl.value;
  if (listEl) {
    const listRect = listEl.getBoundingClientRect();
    // 拖到列表顶部或底部边缘时自动滚动，方便长列表跨屏排序。
    const edgeZone = 36;
    if (clientY < listRect.top + edgeZone) {
      listEl.scrollTop -= 14;
    } else if (clientY > listRect.bottom - edgeZone) {
      listEl.scrollTop += 14;
    }
  }

  const hitEl = document.elementFromPoint(clientX, clientY) as HTMLElement | null;
  const rowEl = hitEl?.closest<HTMLElement>("[data-conflict-mod-id]") ?? null;
  if (rowEl) {
    const targetId = rowEl.dataset.conflictModId ?? "";
    if (!targetId || targetId === pointerDrag.sourceModId) {
      dragOverModId.value = "";
      return;
    }
    const rect = rowEl.getBoundingClientRect();
    dragOverModId.value = targetId;
    dragOverPosition.value = clientY < rect.top + rect.height / 2 ? "before" : "after";
    return;
  }

  // 指针略微拖出首项上方或末项下方时，自动吸附到列表首尾，避免脱靶。
  const visible = visibleModRows.value;
  if (listEl && visible.length) {
    const listRect = listEl.getBoundingClientRect();
    if (clientY <= listRect.top + 8 && visible[0].modId !== pointerDrag.sourceModId) {
      dragOverModId.value = visible[0].modId;
      dragOverPosition.value = "before";
      return;
    }
    const lastRow = visible[visible.length - 1];
    if (clientY >= listRect.bottom - 8 && lastRow.modId !== pointerDrag.sourceModId) {
      dragOverModId.value = lastRow.modId;
      dragOverPosition.value = "after";
      return;
    }
  }
  dragOverModId.value = "";
}

function onGlobalPointerMove(event: PointerEvent) {
  if (!pointerDrag || event.pointerId !== pointerDrag.pointerId) return;
  if (!pointerDrag.started) {
    const dx = event.clientX - pointerDrag.startX;
    const dy = event.clientY - pointerDrag.startY;
    if (dx * dx + dy * dy < 16) return;
    pointerDrag.started = true;
    draggingModId.value = pointerDrag.sourceModId;
    selectedModId.value = pointerDrag.sourceModId;
  }
  event.preventDefault();
  updatePointerDragTarget(event.clientX, event.clientY);
}

function onGlobalPointerUp(event: PointerEvent) {
  if (!pointerDrag || event.pointerId !== pointerDrag.pointerId) return;
  const session = pointerDrag;
  const targetId = dragOverModId.value;
  const pos = dragOverPosition.value;
  cleanupPointerDrag();

  if (!session.started) return;
  suppressRowClickUntil = Date.now() + 180;
  if (!targetId || targetId === session.sourceModId) return;

  const current = [...draftOrder.value];
  const fromIdx = current.indexOf(session.sourceModId);
  const targetIdx = current.indexOf(targetId);
  if (fromIdx < 0 || targetIdx < 0) return;
  const [moved] = current.splice(fromIdx, 1);
  const adjustedTarget = fromIdx < targetIdx ? targetIdx - 1 : targetIdx;
  const insertAt = pos === "after" ? adjustedTarget + 1 : adjustedTarget;
  current.splice(insertAt, 0, moved);
  draftOrder.value = current;
}

function onGlobalPointerCancel(event: PointerEvent) {
  if (!pointerDrag || event.pointerId !== pointerDrag.pointerId) return;
  cleanupPointerDrag();
}

function startPointerDrag(event: PointerEvent, modId: string, immediate = false) {
  if (props.isApplying || props.busyGlobal || event.button !== 0) return;
  const target = event.target as HTMLElement | null;
  if (!immediate && target?.closest(".row-actions, button")) {
    return;
  }
  cleanupPointerDrag();
  pointerDrag = {
    sourceModId: modId,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    started: immediate,
  };
  if (immediate) {
    event.preventDefault();
    draggingModId.value = modId;
    selectedModId.value = modId;
  }
  window.addEventListener("pointermove", onGlobalPointerMove, { passive: false });
  window.addEventListener("pointerup", onGlobalPointerUp);
  window.addEventListener("pointercancel", onGlobalPointerCancel);
}

function cleanupPointerDrag() {
  pointerDrag = null;
  draggingModId.value = "";
  dragOverModId.value = "";
  window.removeEventListener("pointermove", onGlobalPointerMove);
  window.removeEventListener("pointerup", onGlobalPointerUp);
  window.removeEventListener("pointercancel", onGlobalPointerCancel);
}

onBeforeUnmount(() => {
  cleanupPointerDrag();
});
</script>

<template>
  <section class="conflict-manager">
    <div v-if="modRows.length" class="conflict-action-bar">
      <div class="conflict-summary-meta">
        <span class="summary-chip">
          {{ l("冲突 MOD ", "Conflicting MODs: ") }}<strong>{{ modRows.length }}</strong>{{ l(" 个", "") }}
        </span>
        <span class="summary-chip">
          {{ l("冲突文件 ", "Conflicting Files: ") }}<strong>{{ resolvedConflictFiles.length }}</strong>{{ l(" 个", "") }}
        </span>
        <span v-if="overriddenModCount > 0" class="summary-chip warn">
          {{ l("存在被覆盖 ", "Overridden: ") }}<strong>{{ overriddenModCount }}</strong>{{ l(" 个", "") }}
        </span>
        <span class="summary-hint">{{ l("从上到下优先级递减（#1 最高），拖拽或点击按钮调整顺序", "Higher rank = higher priority (#1 wins). Drag rows or use buttons to reorder.") }}</span>
      </div>

      <div class="conflict-action-controls">
        <span v-if="hasUnsavedChanges" class="pending-badge">
          {{ l(`未应用调整 · 预计更新 ${predictedChangedFileCount} 个文件`, `Unsaved · ${predictedChangedFileCount} file(s) will update`) }}
        </span>
        <button
          v-if="hasUnsavedChanges"
          type="button"
          class="cm-btn subtle"
          :disabled="props.isApplying || props.busyGlobal"
          @click="resetDraftOrder"
        >
          {{ l("撤销调整", "Revert") }}
        </button>
        <button
          type="button"
          class="cm-btn"
          :class="hasUnsavedChanges ? 'primary' : 'subtle'"
          :disabled="props.isApplying || props.busyGlobal"
          @click="handleApplyOrder"
        >
          <UiIcon v-if="props.isApplying" name="loader" class="spinning-icon" />
          <span>
            {{
              props.isApplying
                ? l("正在应用...", "Applying...")
                : hasUnsavedChanges
                  ? l("应用优先级", "Apply Priority")
                  : l("重新校验并同步", "Re-verify & Sync")
            }}
          </span>
        </button>
      </div>
    </div>

    <p v-if="props.errorMessage" class="cm-banner error">{{ props.errorMessage }}</p>
    <p v-else-if="props.statusMessage" class="cm-banner ok">{{ props.statusMessage }}</p>

    <div v-if="modRows.length" class="conflict-split-layout">
      <!-- 左侧：全局冲突 MOD 优先级列表 -->
      <section class="conflict-priority-pane">
        <div class="pane-toolbar">
          <label class="search-field">
            <UiIcon name="search" class="search-icon" />
            <input
              v-model="searchQuery"
              type="search"
              :placeholder="l('搜索冲突 MOD 或冲突位置（如 冰狼、pl072、太刀）...', 'Search conflicting MODs or locations (e.g. Direwolf, pl072, Long Sword)...')"
            />
          </label>

          <div class="filter-pills">
            <button
              type="button"
              class="filter-pill"
              :class="{ active: statusFilter === 'all' }"
              @click="statusFilter = 'all'"
            >
              {{ l("全部", "All") }} ({{ modRows.length }})
            </button>
            <button
              type="button"
              class="filter-pill"
              :class="{ active: statusFilter === 'overridden' }"
              @click="statusFilter = 'overridden'"
            >
              {{ l("存在被覆盖", "Overridden") }} ({{ overriddenModCount }})
            </button>
            <button
              v-if="selectedModRow"
              type="button"
              class="filter-pill"
              :class="{ active: focusCompetitorsOnly }"
              :title="l(`仅显示与「${selectedModRow.name}」存在文件冲突的 MOD`, `Show only MODs conflicting with '${selectedModRow.name}'`)"
              @click="focusCompetitorsOnly = !focusCompetitorsOnly"
            >
              {{ l("仅看当前对手", "Competitors Only") }} ({{ selectedModRow.competitorIds.length + 1 }})
            </button>
          </div>
        </div>

        <ol
          v-if="visibleModRows.length"
          ref="priorityListEl"
          class="priority-list"
          :class="{ 'is-reordering': Boolean(draggingModId) }"
        >
          <li
            v-for="(row, visibleIndex) in visibleModRows"
            :key="row.modId"
            :data-conflict-mod-id="row.modId"
            class="priority-item"
            :class="{
              selected: selectedModRow?.modId === row.modId,
              dragging: draggingModId === row.modId,
              'drop-before': dragOverModId === row.modId && dragOverPosition === 'before',
              'drop-after': dragOverModId === row.modId && dragOverPosition === 'after',
            }"
            @click="handleRowClick(row.modId)"
            @pointerdown="startPointerDrag($event, row.modId, false)"
          >
            <span
              class="drag-grip"
              :title="l('按住拖拽调整优先级', 'Drag to reorder priority')"
              aria-hidden="true"
              @pointerdown.stop="startPointerDrag($event, row.modId, true)"
            >
              <UiIcon name="grip" />
            </span>

            <span class="rank-badge" :class="{ top: row.rank === 1 }">
              #{{ row.rank }}
            </span>

            <img
              v-if="props.studioCovers[row.modId]?.thumbDataUrl"
              :src="props.studioCovers[row.modId].thumbDataUrl"
              :alt="row.name"
              class="row-thumb"
              loading="lazy"
            />

            <div class="row-main">
              <div class="row-title-line">
                <strong class="row-name" :title="row.name">{{ row.name }}</strong>
                <span
                  class="status-pill"
                  :class="`state-${row.status}`"
                  :title="
                    row.status === 'allWon'
                      ? l(`全部 ${row.modTotalFiles} 个文件（含 ${row.totalFiles} 个冲突文件）均正常生效`, `All ${row.modTotalFiles} files (including ${row.totalFiles} conflicting) are active`)
                      : row.status === 'allLost'
                        ? l(`全部 ${row.modTotalFiles} 个文件均被更高优先级 MOD 覆盖，当前未生效`, `All ${row.modTotalFiles} files are overridden by higher-priority MODs`)
                        : l(`共 ${row.modTotalFiles} 个文件，其中 ${row.lostFiles} 个冲突文件被覆盖，其余 ${row.activeModFiles} 个文件仍正常生效`, `${row.lostFiles} of ${row.modTotalFiles} files overridden; ${row.activeModFiles} remain active`)
                  "
                >
                  <template v-if="row.status === 'allWon'">{{ l("全部生效", "All Active") }}</template>
                  <template v-else-if="row.status === 'allLost'">{{ l("完全被覆盖", "Fully Overridden") }}</template>
                  <template v-else>{{ l("部分被覆盖", "Partial") }} ({{ row.lostFiles }}/{{ row.modTotalFiles }})</template>
                </span>
              </div>

              <div class="row-locations">
                <span
                  v-for="tag in row.locationTags.slice(0, 3)"
                  :key="tag"
                  class="location-tag"
                >
                  {{ tag }}
                </span>
                <span v-if="row.locationTags.length > 3" class="location-tag more">
                  +{{ row.locationTags.length - 3 }} {{ l("处", "more") }}
                </span>
              </div>
            </div>

            <div class="row-actions" @click.stop>
              <button
                type="button"
                class="row-icon-btn"
                :title="l('置顶（设为最高优先级）', 'Move to top (highest priority)')"
                :aria-label="l('置顶', 'Move to top')"
                :disabled="row.rank === 1 || props.isApplying || props.busyGlobal"
                @click="moveModToTop(row.modId)"
              >
                <UiIcon name="arrowToTop" />
              </button>
              <button
                type="button"
                class="row-icon-btn"
                :title="l('上移一位', 'Move up')"
                :aria-label="l('上移', 'Move up')"
                :disabled="visibleIndex === 0 || props.isApplying || props.busyGlobal"
                @click="moveModRelative(row.modId, -1)"
              >
                <UiIcon name="arrowUp" />
              </button>
              <button
                type="button"
                class="row-icon-btn"
                :title="l('下移一位', 'Move down')"
                :aria-label="l('下移', 'Move down')"
                :disabled="visibleIndex + 1 === visibleModRows.length || props.isApplying || props.busyGlobal"
                @click="moveModRelative(row.modId, 1)"
              >
                <UiIcon name="arrowDown" />
              </button>
            </div>
          </li>
        </ol>

        <div v-else class="pane-empty">
          {{ l("没有匹配当前筛选条件的冲突 MOD。", "No conflicting MODs match the current filter.") }}
        </div>
      </section>

      <!-- 右侧：当前选中 MOD 的冲突对手、冲突位置与文件明细 -->
      <aside class="conflict-detail-pane">
        <template v-if="selectedModRow">
          <header class="detail-head">
            <div class="detail-title-wrap">
              <div class="detail-title-row">
                <span class="rank-badge" :class="{ top: selectedModRow.rank === 1 }">
                  #{{ selectedModRow.rank }}
                </span>
                <h3>{{ selectedModRow.name }}</h3>
              </div>
              <p class="detail-subtitle">
                {{ l(`共 ${selectedModRow.modTotalFiles} 个文件（其中 ${selectedModRow.totalFiles} 个涉及冲突）：`, `${selectedModRow.modTotalFiles} total files (${selectedModRow.totalFiles} conflicting): `) }}
                <strong>{{ selectedModRow.activeModFiles }}</strong>{{ l(" 个正常生效，", " active, ") }}
                <strong :class="{ 'text-danger': selectedModRow.lostFiles > 0 }">
                  {{ selectedModRow.lostFiles }}
                </strong>
                {{ l(" 个被更高优先级 MOD 覆盖", " overridden by higher-priority MODs") }}
              </p>
            </div>

            <button
              v-if="selectedModCanRemap && selectedModRow.mod"
              type="button"
              class="cm-btn subtle"
              :disabled="props.isApplying || props.busyGlobal"
              :title="l('改绑到其他空闲槽位，可彻底消除防具/武器槽位冲突', 'Remap to a free slot to eliminate armor/weapon slot conflicts')"
              @click="emit('manageRemap', selectedModRow.mod)"
            >
              <UiIcon name="swap" />
              <span>{{ l("改绑避开冲突", "Remap Slot") }}</span>
            </button>
          </header>

          <section class="detail-section">
            <div class="section-label">
              <span>{{ l(`冲突对手（${selectedModCompetitors.length}）`, `Conflicting MODs (${selectedModCompetitors.length})`) }}</span>
              <small>{{ l("点击可切换查看，或一键将当前 MOD 移到对方上方", "Click to inspect, or move the selected MOD above a competitor") }}</small>
            </div>
            <ul class="competitor-list">
              <li
                v-for="comp in selectedModCompetitors"
                :key="comp.modId"
                class="competitor-item"
              >
                <button
                  type="button"
                  class="competitor-jump"
                  @click="selectedModId = comp.modId"
                >
                  <span class="comp-rank">#{{ comp.rank }}</span>
                  <span class="comp-name" :title="comp.name">{{ comp.name }}</span>
                  <span class="comp-relation" :class="comp.overridesSelected ? 'is-higher' : 'is-lower'">
                    {{
                      comp.overridesSelected
                        ? l(`压制本项 (${comp.wonByCompetitor})`, `Overrides (${comp.wonByCompetitor})`)
                        : l(`已被压制 (${comp.wonBySelected})`, `Overridden (${comp.wonBySelected})`)
                    }}
                  </span>
                </button>
                <button
                  v-if="comp.overridesSelected"
                  type="button"
                  class="cm-mini-btn"
                  :disabled="props.isApplying || props.busyGlobal"
                  @click="moveSelectedAbove(comp.modId)"
                >
                  {{ l("移至其上方", "Move Above") }}
                </button>
              </li>
            </ul>
          </section>

          <section class="detail-section locations-section">
            <div class="section-label">
              <span>{{ l(`冲突位置与文件明细（${selectedLocationGroups.length} 处）`, `Conflict Locations & Files (${selectedLocationGroups.length})`) }}</span>
              <small>{{ l("展开可查看具体文件路径与参与竞争的 MOD", "Expand to inspect file paths and priority competition") }}</small>
            </div>

            <div class="location-group-list">
              <details
                v-for="group in selectedLocationGroups"
                :key="group.key"
                class="location-card"
                :open="selectedLocationGroups.length <= 3"
              >
                <summary class="location-card-summary">
                  <div class="loc-summary-left">
                    <UiIcon name="chevron" class="loc-chevron" />
                    <strong class="loc-title">{{ group.label }}</strong>
                    <span class="loc-count">{{ l(`${group.files.length} 个文件`, `${group.files.length} file(s)`) }}</span>
                  </div>
                  <span
                    class="loc-winner-badge"
                    :class="group.lostCount === 0 ? 'won' : group.wonCount === 0 ? 'lost' : 'mixed'"
                  >
                    <template v-if="group.lostCount === 0">{{ l("由本 MOD 生效", "Active from this MOD") }}</template>
                    <template v-else-if="group.singleOverrideWinnerName">
                      {{ l(`被「${group.singleOverrideWinnerName}」覆盖`, `Overridden by "${group.singleOverrideWinnerName}"`) }}
                    </template>
                    <template v-else-if="group.wonCount === 0">{{ l("被更高优先级覆盖", "Overridden") }}</template>
                    <template v-else>{{ l(`部分生效（胜 ${group.wonCount} / 负 ${group.lostCount}）`, `Partial (Won ${group.wonCount} / Lost ${group.lostCount})`) }}</template>
                  </span>
                </summary>

                <ul class="loc-file-list">
                  <li v-for="file in group.files" :key="file.deployRelativePath" class="loc-file-row">
                    <div class="loc-file-path-line">
                      <code class="loc-file-path">{{ file.deployRelativePath }}</code>
                      <span
                        class="file-winner-tag"
                        :class="file.winnerModId === selectedModRow.modId ? 'won' : 'lost'"
                      >
                        {{
                          file.winnerModId === selectedModRow.modId
                            ? l("本 MOD 生效", "Active")
                            : l(`生效：${modDisplayName(file.winnerModId)}`, `Winner: ${modDisplayName(file.winnerModId)}`)
                        }}
                      </span>
                    </div>
                    <div class="loc-file-competitors">
                      {{ l("竞争顺序：", "Priority: ") }}
                      <span
                        v-for="(pid, idx) in file.participantModIds"
                        :key="pid"
                        class="file-comp-chip"
                        :class="{
                          winner: pid === file.winnerModId,
                          current: pid === selectedModRow.modId,
                        }"
                      >
                        {{ idx + 1 }}. {{ modDisplayName(pid) }}
                      </span>
                    </div>
                  </li>
                </ul>
              </details>
            </div>
          </section>
        </template>
      </aside>
    </div>

    <div v-else class="conflict-empty-state">
      <UiIcon name="layers" class="empty-state-icon" />
      <strong>{{ l("当前没有已启用 MOD 之间的文件冲突", "No file conflicts among enabled MODs") }}</strong>
      <p>{{ l("当两个或多个已启用的 MOD 替换了相同的游戏文件时，会在这里汇总展示并支持拖拽排序。", "When two or more enabled MODs overwrite the same game files, they appear here for drag-and-drop priority sorting.") }}</p>
    </div>
  </section>
</template>

<style scoped>
.conflict-manager {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  gap: 12px;
  background: var(--ui-canvas);
  color: var(--ui-text);
}

.conflict-action-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  padding: 11px 15px;
  border: 1px solid var(--ui-border);
  border-radius: 10px;
  background: var(--ui-surface);
}

.conflict-summary-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.summary-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 9px;
  border-radius: 999px;
  border: 1px solid var(--ui-border);
  background: var(--ui-surface-raised);
  color: var(--ui-text-soft);
  font-size: 0.78rem;
}

.summary-chip strong {
  color: var(--ui-text);
  font-weight: 650;
}

.summary-chip.warn {
  border-color: rgba(217, 119, 87, 0.32);
  background: var(--ui-accent-soft);
  color: var(--ui-accent-text);
}

.summary-chip.warn strong {
  color: var(--ui-accent-text);
}

.summary-hint {
  font-size: 0.78rem;
  color: var(--ui-muted);
}

.conflict-action-controls {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.pending-badge {
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid rgba(217, 119, 87, 0.38);
  background: var(--ui-accent-soft);
  color: var(--ui-accent-text);
  font-size: 0.78rem;
  font-weight: 600;
}

.cm-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 7px 13px;
  border-radius: 8px;
  border: 1px solid var(--ui-border-strong) !important;
  background: var(--ui-surface) !important;
  color: var(--ui-text) !important;
  font-size: 0.81rem;
  font-weight: 600;
  cursor: pointer;
  transition: background 140ms ease, border-color 140ms ease;
}

.cm-btn:hover:not(:disabled) {
  background: var(--ui-surface-raised) !important;
  border-color: var(--ui-muted) !important;
}

.cm-btn.subtle {
  color: var(--ui-text-soft) !important;
}

.cm-btn.primary {
  background: var(--ui-accent) !important;
  border-color: var(--ui-accent) !important;
  color: #ffffff !important;
}

.cm-btn.primary:hover:not(:disabled) {
  background: var(--ui-accent-hover) !important;
  border-color: var(--ui-accent-hover) !important;
}

.cm-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.cm-btn :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.cm-banner {
  margin: 0;
  padding: 9px 13px;
  border-radius: 8px;
  font-size: 0.82rem;
  line-height: 1.45;
}

.cm-banner.error {
  border: 1px solid rgba(186, 91, 81, 0.35);
  background: rgba(186, 91, 81, 0.08);
  color: var(--ui-red);
}

.cm-banner.ok {
  border: 1px solid rgba(154, 101, 72, 0.32);
  background: rgba(154, 101, 72, 0.09);
  color: var(--ui-green);
}

.conflict-split-layout {
  flex: 1 1 auto;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(360px, 1.12fr) minmax(340px, 1fr);
  gap: 12px;
}

.conflict-priority-pane,
.conflict-detail-pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border: 1px solid var(--ui-border);
  border-radius: 10px;
  background: var(--ui-surface);
  overflow: hidden;
}

.pane-toolbar {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 11px 12px;
  border-bottom: 1px solid var(--ui-border);
  background: var(--ui-surface-raised);
}

.search-field {
  position: relative;
  display: flex;
  align-items: center;
}

.search-icon {
  position: absolute;
  left: 10px;
  width: 14px;
  height: 14px;
  color: var(--ui-dim);
  pointer-events: none;
}

.search-field input {
  width: 100%;
  padding: 7px 10px 7px 30px;
  border: 1px solid var(--ui-border-strong);
  border-radius: 8px;
  background: var(--ui-surface);
  color: var(--ui-text);
  font-size: 0.81rem;
}

.search-field input:focus {
  outline: none;
  border-color: var(--ui-accent);
}

.filter-pills {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.filter-pill {
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid var(--ui-border) !important;
  background: var(--ui-surface) !important;
  color: var(--ui-text-soft) !important;
  font-size: 0.76rem;
  font-weight: 550;
  cursor: pointer;
}

.filter-pill:hover {
  border-color: var(--ui-border-strong) !important;
  color: var(--ui-text) !important;
}

.filter-pill.active {
  border-color: rgba(217, 119, 87, 0.45) !important;
  background: var(--ui-accent-soft) !important;
  color: var(--ui-accent-text) !important;
  font-weight: 650;
}

.priority-list {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  margin: 0;
  padding: 8px;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.priority-list.is-reordering,
.priority-list.is-reordering * {
  user-select: none;
  -webkit-user-select: none;
  cursor: grabbing !important;
}

.priority-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 9px 10px;
  border: 1px solid var(--ui-border);
  border-radius: 9px;
  background: var(--ui-surface);
  cursor: grab;
  touch-action: none;
  user-select: none;
  -webkit-user-select: none;
  transition: border-color 120ms ease, background 120ms ease, box-shadow 120ms ease;
}

.priority-item:hover {
  border-color: var(--ui-border-strong);
  background: var(--ui-surface-raised);
}

.priority-item.selected {
  border-color: rgba(217, 119, 87, 0.55);
  background: #fdf9f6;
  box-shadow: 0 0 0 2px rgba(217, 119, 87, 0.12);
}

.priority-item.dragging {
  opacity: 0.45;
}

.priority-item.drop-before::before,
.priority-item.drop-after::after {
  content: "";
  position: absolute;
  left: 8px;
  right: 8px;
  height: 2px;
  border-radius: 2px;
  background: var(--ui-accent);
}

.priority-item.drop-before::before {
  top: -4px;
}

.priority-item.drop-after::after {
  bottom: -4px;
}

.drag-grip {
  display: inline-flex;
  color: var(--ui-dim);
  cursor: grab;
  flex: none;
}

.drag-grip :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.rank-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 30px;
  height: 22px;
  padding: 0 6px;
  border-radius: 6px;
  border: 1px solid var(--ui-border);
  background: var(--ui-surface-raised);
  color: var(--ui-text-soft);
  font-size: 0.74rem;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  flex: none;
}

.rank-badge.top {
  border-color: rgba(217, 119, 87, 0.45);
  background: var(--ui-accent-soft);
  color: var(--ui-accent-text);
}

.row-thumb {
  width: 28px;
  height: 40px;
  object-fit: cover;
  border-radius: 5px;
  border: 1px solid var(--ui-border);
  background: #141312;
  flex: none;
}

.row-main {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.row-title-line {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.row-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.84rem;
  font-weight: 620;
  color: var(--ui-text);
}

.status-pill {
  flex: none;
  padding: 2px 7px;
  border-radius: 999px;
  font-size: 0.71rem;
  font-weight: 620;
}

.status-pill.state-allWon {
  background: rgba(154, 101, 72, 0.12);
  color: var(--ui-green);
}

.status-pill.state-partial {
  background: var(--ui-accent-soft);
  color: var(--ui-accent-text);
}

.status-pill.state-allLost {
  background: rgba(186, 91, 81, 0.12);
  color: var(--ui-red);
}

.row-locations {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
}

.location-tag {
  max-width: 190px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 1px 7px;
  border-radius: 5px;
  border: 1px solid var(--ui-border);
  background: var(--ui-surface-raised);
  color: var(--ui-muted);
  font-size: 0.71rem;
}

.location-tag.more {
  background: transparent;
  color: var(--ui-dim);
}

.row-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.row-icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 26px;
  padding: 0;
  border-radius: 6px;
  border: 1px solid var(--ui-border) !important;
  background: var(--ui-surface) !important;
  color: var(--ui-text-soft) !important;
  font-size: 0.72rem;
  font-weight: 650;
  cursor: pointer;
}

.row-icon-btn:hover:not(:disabled) {
  border-color: var(--ui-border-strong) !important;
  background: var(--ui-surface-raised) !important;
  color: var(--ui-text) !important;
}

.row-icon-btn:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.row-icon-btn :deep(.ui-icon) {
  width: 13px;
  height: 13px;
}

.pane-empty {
  padding: 36px 18px;
  text-align: center;
  color: var(--ui-muted);
  font-size: 0.84rem;
}

/* 右侧详情面板 */
.conflict-detail-pane {
  padding: 14px 16px;
  gap: 14px;
  overflow-y: auto;
}

.detail-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--ui-border);
}

.detail-title-wrap {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.detail-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.detail-title-row h3 {
  margin: 0;
  font-size: 0.96rem;
  font-weight: 680;
  color: var(--ui-text);
  word-break: break-word;
}

.detail-subtitle {
  margin: 0;
  font-size: 0.79rem;
  color: var(--ui-muted);
}

.detail-subtitle strong {
  color: var(--ui-text);
}

.detail-subtitle strong.text-danger {
  color: var(--ui-red);
}

.detail-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.section-label {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}

.section-label span {
  font-size: 0.82rem;
  font-weight: 650;
  color: var(--ui-text);
}

.section-label small {
  font-size: 0.74rem;
  color: var(--ui-dim);
}

.competitor-list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.competitor-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

.competitor-jump {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border: 1px solid var(--ui-border) !important;
  border-radius: 8px;
  background: var(--ui-surface-raised) !important;
  color: var(--ui-text) !important;
  text-align: left;
  cursor: pointer;
}

.competitor-jump:hover {
  border-color: var(--ui-border-strong) !important;
  background: var(--ui-surface) !important;
}

.comp-rank {
  font-size: 0.73rem;
  font-weight: 700;
  color: var(--ui-muted);
  font-variant-numeric: tabular-nums;
  flex: none;
}

.comp-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.8rem;
  font-weight: 560;
}

.comp-relation {
  flex: none;
  font-size: 0.72rem;
  font-weight: 600;
}

.comp-relation.is-higher {
  color: var(--ui-red);
}

.comp-relation.is-lower {
  color: var(--ui-green);
}

.cm-mini-btn {
  flex: none;
  padding: 6px 10px;
  border-radius: 7px;
  border: 1px solid rgba(217, 119, 87, 0.42) !important;
  background: var(--ui-accent-soft) !important;
  color: var(--ui-accent-text) !important;
  font-size: 0.75rem;
  font-weight: 620;
  cursor: pointer;
}

.cm-mini-btn:hover:not(:disabled) {
  background: var(--ui-accent) !important;
  border-color: var(--ui-accent) !important;
  color: #ffffff !important;
}

.cm-mini-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.location-group-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.location-card {
  border: 1px solid var(--ui-border);
  border-radius: 9px;
  background: var(--ui-surface-raised);
  overflow: hidden;
}

.location-card-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 9px 11px;
  cursor: pointer;
  list-style: none;
  user-select: none;
}

.location-card-summary::-webkit-details-marker {
  display: none;
}

.loc-summary-left {
  display: flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
}

.loc-chevron {
  width: 14px;
  height: 14px;
  color: var(--ui-dim);
  flex: none;
  transition: transform 140ms ease;
}

.location-card[open] .loc-chevron {
  transform: rotate(90deg);
}

.loc-title {
  font-size: 0.82rem;
  font-weight: 620;
  color: var(--ui-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.loc-count {
  font-size: 0.72rem;
  color: var(--ui-dim);
  flex: none;
}

.loc-winner-badge {
  flex: none;
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 0.72rem;
  font-weight: 600;
}

.loc-winner-badge.won {
  background: rgba(154, 101, 72, 0.12);
  color: var(--ui-green);
}

.loc-winner-badge.lost {
  background: rgba(186, 91, 81, 0.12);
  color: var(--ui-red);
}

.loc-winner-badge.mixed {
  background: var(--ui-accent-soft);
  color: var(--ui-accent-text);
}

.loc-file-list {
  margin: 0;
  padding: 8px 11px 10px;
  list-style: none;
  border-top: 1px solid var(--ui-border);
  background: var(--ui-surface);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.loc-file-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-bottom: 7px;
  border-bottom: 1px dashed var(--ui-border);
}

.loc-file-row:last-child {
  padding-bottom: 0;
  border-bottom: 0;
}

.loc-file-path-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.loc-file-path {
  font-size: 0.74rem;
  color: var(--ui-text-soft);
  word-break: break-all;
}

.file-winner-tag {
  flex: none;
  font-size: 0.71rem;
  font-weight: 620;
}

.file-winner-tag.won {
  color: var(--ui-green);
}

.file-winner-tag.lost {
  color: var(--ui-red);
}

.loc-file-competitors {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
  font-size: 0.72rem;
  color: var(--ui-dim);
}

.file-comp-chip {
  padding: 1px 6px;
  border-radius: 4px;
  border: 1px solid var(--ui-border);
  background: var(--ui-surface-raised);
  color: var(--ui-muted);
}

.file-comp-chip.winner {
  border-color: rgba(154, 101, 72, 0.35);
  background: rgba(154, 101, 72, 0.1);
  color: var(--ui-green);
  font-weight: 600;
}

.file-comp-chip.current:not(.winner) {
  border-color: rgba(217, 119, 87, 0.35);
  color: var(--ui-accent-text);
}

.conflict-empty-state {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 40px 24px;
  border: 1px dashed var(--ui-border-strong);
  border-radius: 10px;
  background: var(--ui-surface);
  text-align: center;
}

.empty-state-icon {
  width: 34px;
  height: 34px;
  color: var(--ui-dim);
  opacity: 0.75;
}

.conflict-empty-state strong {
  font-size: 0.92rem;
  color: var(--ui-text);
}

.conflict-empty-state p {
  margin: 0;
  max-width: 440px;
  font-size: 0.81rem;
  color: var(--ui-muted);
  line-height: 1.5;
}

.spinning-icon {
  animation: cm-spin 0.9s linear infinite;
}

@keyframes cm-spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 980px) {
  .conflict-split-layout {
    grid-template-columns: 1fr;
  }
}
</style>
