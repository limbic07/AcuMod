<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import type {
  InstalledModSummary,
  ModBranchGroup,
  ModCategory,
  ModMetadataPatch,
  ModelReplacement,
} from "../api/modLibrary";
import {
  getStudioPreviewCoverFull,
  type StudioBatchCaptureProgress,
  type StudioPreviewCoverEntry,
} from "../api/studioPreview";
import { localizeGameText, type GameTextLanguage } from "../domain/gameText";
import { armorTargetDisplayLabel } from "../domain/armorLabels";
import { compareNaturalText } from "../domain/textSort";
import { l, localizeCategoryName, localizeDomainTerm } from "../i18n";
import UiIcon from "./UiIcon.vue";

type EditableField = "name" | "note";

interface ModDraft {
  displayName?: string;
  note?: string;
}

interface PointerReorderState {
  sourceItemKey: string;
  sourceModIds: string[];
  pointerId: number;
  targetItemKey: string;
  targetModIds: string[];
  placeAfter: boolean;
}

const props = defineProps<{
  mods: InstalledModSummary[];
  allMods: InstalledModSummary[];
  branchGroups: ModBranchGroup[];
  gameTextLanguage: GameTextLanguage;
  installedModCount: number;
  categories: ModCategory[];
  conflictingModIds: Set<string>;
  conflictPartnerNames: Record<string, string[]>;
  activeModAction: string;
  openingModFolderId: string;
  metadataSavingModId: string;
  metadataErrorModId: string;
  metadataError: string;
  canReorder: boolean;
  reorderingModId: string;
  activeBatchAction: string;
  updatingBranchGroups: boolean;
  studioCovers: Record<string, StudioPreviewCoverEntry>;
  capturingStudioModId: string;
  studioBatchProgress: StudioBatchCaptureProgress | null;
}>();

const emit = defineEmits<{
  updateMetadata: [mod: InstalledModSummary, patch: ModMetadataPatch];
  createCategory: [mod: InstalledModSummary];
  updateBranchGroupCategory: [group: ModBranchGroup, categoryId: string | null, selected: boolean];
  createCategoryForBranchGroup: [group: ModBranchGroup];
  openFolder: [mod: InstalledModSummary];
  enable: [mod: InstalledModSummary];
  disable: [mod: InstalledModSummary];
  uninstall: [mod: InstalledModSummary];
  manageRemap: [mod: InstalledModSummary];
  reorder: [modIds: string[], targetModIds: string[], placeAfter: boolean];
  batchEnable: [mods: InstalledModSummary[]];
  batchDisable: [mods: InstalledModSummary[]];
  batchUninstall: [mods: InstalledModSummary[]];
  createBranchGroup: [mods: InstalledModSummary[]];
  renameBranchGroup: [group: ModBranchGroup, name: string];
  ungroupMods: [mods: InstalledModSummary[]];
  captureStudioCover: [mod: InstalledModSummary];
  openStudioCover: [mod: InstalledModSummary];
  openModCardDetail: [payload: { mod: InstalledModSummary; branchGroup: ModBranchGroup | null; branchMods: InstalledModSummary[] }];
  batchCaptureStudioCovers: [mods: InstalledModSummary[], skipExisting: boolean];
  cancelStudioBatchCapture: [];
}>();

const editingCell = ref<{ modId: string; field: EditableField } | null>(null);
const editingCategoryModId = ref("");
const editingCategoryGroupId = ref("");
const editingInputs = ref<HTMLInputElement[]>([]);
const drafts = reactive<Record<string, ModDraft>>({});
const expandedModIds = ref(new Set<string>());
const draggedItemKey = ref("");
const dropTargetItemKey = ref("");
const pointerReorderState = ref<PointerReorderState | null>(null);
const modTableScroll = ref<HTMLElement | null>(null);
const reorderIndicatorTop = ref<number | null>(null);
const selectedModIds = ref(new Set<string>());
const expandedBranchGroupIds = ref(new Set<string>());
const editingBranchGroupId = ref("");
const branchGroupNameDraft = ref("");

function localizedGameText(value: string) {
  return localizeGameText(value, props.gameTextLanguage);
}

const branchGroupByModId = computed(() => {
  const byModId = new Map<string, ModBranchGroup>();
  for (const group of props.branchGroups) {
    for (const modId of group.modIds) {
      byModId.set(modId, group);
    }
  }
  return byModId;
});

const selectedMods = computed(() =>
  props.mods.filter((mod) => selectedModIds.value.has(mod.id)),
);
const selectedDisabledMods = computed(() => selectedMods.value.filter((mod) => !mod.enabled));
const selectedEnabledMods = computed(() => selectedMods.value.filter((mod) => mod.enabled));
const allVisibleModsSelected = computed(
  () => props.mods.length > 0 && selectedMods.value.length === props.mods.length,
);
const someVisibleModsSelected = computed(
  () => selectedMods.value.length > 0 && !allVisibleModsSelected.value,
);
const selectedGroupedMods = computed(() =>
  selectedMods.value.filter((mod) => branchGroupByModId.value.has(mod.id)),
);

/** 判断 MOD 是否属于支持实机拍摄的防具外观 MOD。 */
function isArmorStudioCaptureEligible(mod: InstalledModSummary) {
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

const selectedArmorCaptureMods = computed(() =>
  selectedMods.value.filter((mod) => isArmorStudioCaptureEligible(mod)),
);
const studioBatchRunning = computed(() => Boolean(props.studioBatchProgress?.running));
const studioBatchPercent = computed(() => {
  const p = props.studioBatchProgress;
  if (!p || p.total <= 0) return 0;
  return Math.min(100, Math.round((p.completed / p.total) * 100));
});

const LIBRARY_VIEW_MODE_STORAGE_KEY = "acumod.libraryViewMode";
const PREVIEW_FIRST_STORAGE_KEY = "acumod.iconPreviewFirst";
function loadStoredViewMode(): "list" | "grid" {
  try {
    return window.localStorage.getItem(LIBRARY_VIEW_MODE_STORAGE_KEY) === "grid" ? "grid" : "list";
  } catch {
    return "list";
  }
}
function loadStoredPreviewFirst(): boolean {
  try {
    const raw = window.localStorage.getItem(PREVIEW_FIRST_STORAGE_KEY);
    return raw === null ? true : raw !== "false";
  } catch {
    return true;
  }
}

const viewMode = ref<"list" | "grid">(loadStoredViewMode());
const previewFirst = ref<boolean>(loadStoredPreviewFirst());

/** 图标模式下可视区懒加载的高清 540px 立绘缓存（key = `${modId}:${capturedAtMs}`），避免拉伸 120px 缩略图发糊。 */
const hdCoverUrls = reactive<Record<string, string>>({});
const loadingHdKeys = new Set<string>();
let iconCoverObserver: IntersectionObserver | null = null;

function setViewMode(mode: "list" | "grid") {
  viewMode.value = mode;
  try {
    window.localStorage.setItem(LIBRARY_VIEW_MODE_STORAGE_KEY, mode);
  } catch {
    // 忽略本地存储写入异常
  }
}

function togglePreviewFirst() {
  previewFirst.value = !previewFirst.value;
  try {
    window.localStorage.setItem(PREVIEW_FIRST_STORAGE_KEY, String(previewFirst.value));
  } catch {
    // 忽略本地存储写入异常
  }
}

function coverCacheKey(modId: string): string {
  const ts = props.studioCovers[modId]?.capturedAtMs ?? 0;
  return `${modId}:${ts}`;
}

function iconCardCoverSrc(card: IconGridCardItem): string {
  if (!card.cover) return "";
  const key = coverCacheKey(card.cover.modId);
  return hdCoverUrls[key] || card.cover.thumbDataUrl;
}

async function ensureIconHdCoverLoaded(modId: string) {
  if (!props.studioCovers[modId]) return;
  const key = coverCacheKey(modId);
  if (hdCoverUrls[key] || loadingHdKeys.has(key)) return;
  loadingHdKeys.add(key);
  try {
    const full = await getStudioPreviewCoverFull(modId);
    hdCoverUrls[key] = full.fullDataUrl;
  } catch {
    // 失败时保留缩略图
  } finally {
    loadingHdKeys.delete(key);
  }
}

function bindIconCardLazyHd(el: Element | null, coverModId: string | null) {
  if (!el || !coverModId || !iconCoverObserver) return;
  (el as HTMLElement).dataset.coverModId = coverModId;
  iconCoverObserver.observe(el);
}

interface IconGridCardItem {
  key: string;
  title: string;
  mod: InstalledModSummary;
  branchGroup: ModBranchGroup | null;
  branchMods: InstalledModSummary[];
  cover: StudioPreviewCoverEntry | null;
  enabled: boolean;
  hasConflict: boolean;
  checked: boolean;
  indeterminate: boolean;
}

/** 图标模式下将分支组合并为 1 张折叠卡片，普通 MOD 各自 1 张卡片；开启「带预览优先」时稳定置顶有封面项。 */
const iconGridCards = computed<IconGridCardItem[]>(() => {
  const items: IconGridCardItem[] = [];
  const emittedGroupIds = new Set<string>();

  for (const mod of props.mods) {
    const group = branchGroupForMod(mod);
    if (group) {
      if (emittedGroupIds.has(group.id)) {
        continue;
      }
      emittedGroupIds.add(group.id);
      const members = branchGroupMembers(group);
      const activeMember = members.find((m) => m.enabled) ?? members[0] ?? mod;
      const coverMember =
        members.find((m) => m.enabled && props.studioCovers[m.id]) ??
        members.find((m) => props.studioCovers[m.id]) ??
        null;
      const selState = branchGroupSelectionState(group);
      items.push({
        key: `group:${group.id}`,
        title: group.name,
        mod: activeMember,
        branchGroup: group,
        branchMods: members,
        cover: coverMember ? props.studioCovers[coverMember.id] ?? null : null,
        enabled: members.some((m) => m.enabled),
        hasConflict: members.some((m) => props.conflictingModIds.has(m.id)),
        checked: selState.checked,
        indeterminate: selState.indeterminate,
      });
    } else {
      items.push({
        key: `mod:${mod.id}`,
        title: mod.name,
        mod,
        branchGroup: null,
        branchMods: [],
        cover: props.studioCovers[mod.id] ?? null,
        enabled: mod.enabled,
        hasConflict: props.conflictingModIds.has(mod.id),
        checked: selectedModIds.value.has(mod.id),
        indeterminate: false,
      });
    }
  }

  if (previewFirst.value) {
    const withCover = items.filter((item) => Boolean(item.cover));
    const withoutCover = items.filter((item) => !item.cover);
    return [...withCover, ...withoutCover];
  }
  return items;
});

function toggleIconCardEnabled(card: IconGridCardItem) {
  if (card.branchGroup) {
    const enabledMembers = card.branchMods.filter((m) => m.enabled);
    if (enabledMembers.length) {
      emit("batchDisable", enabledMembers);
    } else {
      emit("enable", card.mod);
    }
    return;
  }
  if (card.mod.enabled) {
    emit("disable", card.mod);
  } else {
    emit("enable", card.mod);
  }
}

function isIconCardToggling(card: IconGridCardItem): boolean {
  if (card.branchGroup) {
    return card.branchMods.some((m) => props.activeModAction === m.id);
  }
  return props.activeModAction === card.mod.id;
}

onMounted(() => {
  iconCoverObserver = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          const modId = (entry.target as HTMLElement).dataset.coverModId;
          if (modId) {
            void ensureIconHdCoverLoaded(modId);
          }
          iconCoverObserver?.unobserve(entry.target);
        }
      }
    },
    { rootMargin: "260px 0px" },
  );
});

onBeforeUnmount(() => {
  iconCoverObserver?.disconnect();
  iconCoverObserver = null;
});

function toggleIconCardSelection(card: IconGridCardItem, event: Event) {
  if (card.branchGroup) {
    toggleBranchGroupSelection(card.branchGroup, event);
  } else {
    toggleModSelection(card.mod.id, event);
  }
}

function openIconCardDetail(card: IconGridCardItem) {
  emit("openModCardDetail", {
    mod: card.mod,
    branchGroup: card.branchGroup,
    branchMods: card.branchMods,
  });
}

function branchGroupForMod(mod: InstalledModSummary) {
  return branchGroupByModId.value.get(mod.id) ?? null;
}

function branchGroupForRow(mod: InstalledModSummary) {
  const group = branchGroupByModId.value.get(mod.id);
  if (!group) {
    throw new Error(l(`MOD ${mod.id} 不属于分支组。`, `MOD ${mod.id} does not belong to a variant group.`));
  }
  return group;
}

function isFirstVisibleBranch(mod: InstalledModSummary, index: number) {
  const group = branchGroupForMod(mod);
  if (!group) {
    return false;
  }
  return !props.mods.slice(0, index).some((candidate) => group.modIds.includes(candidate.id));
}

function isBranchVisible(mod: InstalledModSummary) {
  const group = branchGroupForMod(mod);
  return !group || expandedBranchGroupIds.value.has(group.id);
}

function branchGroupMembers(group: ModBranchGroup) {
  const membersById = new Map(props.allMods.map((mod) => [mod.id, mod]));
  return group.modIds
    .map((modId) => membersById.get(modId))
    .filter((mod): mod is InstalledModSummary => Boolean(mod));
}

function visibleBranchGroupMembers(group: ModBranchGroup) {
  return props.mods.filter((mod) => group.modIds.includes(mod.id));
}

function libraryItemKeyForMod(mod: InstalledModSummary) {
  const group = branchGroupForMod(mod);
  return group ? `group:${group.id}` : `mod:${mod.id}`;
}

function libraryItemModIds(itemKey: string) {
  if (itemKey.startsWith("group:")) {
    const groupId = itemKey.slice("group:".length);
    return props.branchGroups.find((group) => group.id === groupId)?.modIds ?? [];
  }
  return itemKey.startsWith("mod:") ? [itemKey.slice("mod:".length)] : [];
}

function libraryItemIndex(index: number) {
  let itemCount = 0;
  const seenGroupIds = new Set<string>();
  for (const candidate of props.mods.slice(0, index + 1)) {
    const group = branchGroupForMod(candidate);
    if (!group) {
      itemCount += 1;
    } else if (!seenGroupIds.has(group.id)) {
      seenGroupIds.add(group.id);
      itemCount += 1;
    }
  }
  return itemCount;
}

function branchDisplayIndex(mod: InstalledModSummary, index: number) {
  const group = branchGroupForRow(mod);
  const branchIndex = visibleBranchGroupMembers(group).findIndex((candidate) => candidate.id === mod.id);
  return `${libraryItemIndex(index)}.${branchIndex + 1}`;
}

function isLastVisibleBranch(mod: InstalledModSummary, index: number) {
  const group = branchGroupForMod(mod);
  if (!group) {
    return false;
  }
  return !props.mods.slice(index + 1).some((candidate) => group.modIds.includes(candidate.id));
}

function branchGroupCategoryTags(group: ModBranchGroup) {
  const categories = new Map<string, ModCategory>();
  for (const mod of branchGroupMembers(group)) {
    for (const category of mod.categories) {
      categories.set(category.id, category);
    }
  }
  return [...categories.values()]
    .map((category) => ({ ...category, name: categoryDisplayName(category) }))
    .sort((left, right) => compareNaturalText(left.name, right.name));
}

function branchGroupCategorySelectionState(group: ModBranchGroup, categoryId: string) {
  const members = branchGroupMembers(group);
  const selectedCount = members.filter((mod) => mod.categoryIds.includes(categoryId)).length;
  return {
    checked: members.length > 0 && selectedCount === members.length,
    indeterminate: selectedCount > 0 && selectedCount < members.length,
  };
}

function beginBranchGroupCategoryEditing(group: ModBranchGroup) {
  if (isRowActionDisabled()) {
    return;
  }
  editingCategoryModId.value = "";
  editingCategoryGroupId.value = editingCategoryGroupId.value === group.id ? "" : group.id;
}

function closeBranchGroupCategoryMenuWhenFocusLeaves(group: ModBranchGroup, event: FocusEvent) {
  const editor = event.currentTarget as HTMLElement;
  // 点击 label 文字时，复选框取得焦点晚于原按钮的 focusout；等焦点稳定后再判断是否离开菜单。
  requestAnimationFrame(() => {
    if (!editor.contains(document.activeElement) && editingCategoryGroupId.value === group.id) {
      editingCategoryGroupId.value = "";
    }
  });
}

function toggleBranchGroupCategory(group: ModBranchGroup, categoryId: string) {
  const state = branchGroupCategorySelectionState(group, categoryId);
  emit("updateBranchGroupCategory", group, categoryId, !state.checked);
}

function clearBranchGroupCategories(group: ModBranchGroup) {
  emit("updateBranchGroupCategory", group, null, false);
}

function createCategoryForBranchGroup(group: ModBranchGroup) {
  editingCategoryGroupId.value = "";
  emit("createCategoryForBranchGroup", group);
}

function branchGroupReplacementLabels(group: ModBranchGroup) {
  const labels = new Set<string>();
  for (const mod of branchGroupMembers(group)) {
    for (const replacement of mod.modelReplacements) {
      labels.add(`${modelKindLabel(replacement.modelKind)} · ${replacementTargetLabel(replacement)}`);
    }
  }
  return [...labels];
}

function branchGroupSelectionState(group: ModBranchGroup) {
  const members = visibleBranchGroupMembers(group);
  const selectedCount = members.filter((mod) => selectedModIds.value.has(mod.id)).length;
  return {
    checked: members.length > 0 && selectedCount === members.length,
    indeterminate: selectedCount > 0 && selectedCount < members.length,
  };
}

function toggleBranchGroupSelection(group: ModBranchGroup, event: Event) {
  const nextSelectedIds = new Set(selectedModIds.value);
  for (const mod of visibleBranchGroupMembers(group)) {
    if ((event.target as HTMLInputElement).checked) {
      nextSelectedIds.add(mod.id);
    } else {
      nextSelectedIds.delete(mod.id);
    }
  }
  selectedModIds.value = nextSelectedIds;
}

function toggleBranchGroup(group: ModBranchGroup) {
  const next = new Set(expandedBranchGroupIds.value);
  if (next.has(group.id)) {
    next.delete(group.id);
  } else {
    next.add(group.id);
  }
  expandedBranchGroupIds.value = next;
}

function beginBranchGroupRename(group: ModBranchGroup) {
  editingBranchGroupId.value = group.id;
  branchGroupNameDraft.value = group.name;
  void nextTick(() => {
    const input = document.querySelector<HTMLInputElement>(`[data-branch-group-input="${group.id}"]`);
    input?.focus();
    input?.select();
  });
}

function commitBranchGroupRename(group: ModBranchGroup) {
  const name = branchGroupNameDraft.value.trim();
  editingBranchGroupId.value = "";
  if (name && name !== group.name) {
    emit("renameBranchGroup", group, name);
  }
}

function setSelectedModIds(modIds: Iterable<string>) {
  selectedModIds.value = new Set(modIds);
}

function toggleAllVisibleMods(event: Event) {
  const checked = (event.target as HTMLInputElement).checked;
  setSelectedModIds(checked ? props.mods.map((mod) => mod.id) : []);
}

function toggleModSelection(modId: string, event: Event) {
  const nextSelectedIds = new Set(selectedModIds.value);
  if ((event.target as HTMLInputElement).checked) {
    nextSelectedIds.add(modId);
  } else {
    nextSelectedIds.delete(modId);
  }
  selectedModIds.value = nextSelectedIds;
}

function clearSelection() {
  setSelectedModIds([]);
}

function modelKindLabel(modelKind: string) {
  const labels: Record<string, string> = {
    weapon: l("武器", "Weapon"),
    armor: l("防具", "Armor"),
    hair: l("发型", "Hairstyle"),
    palicoWeapon: l("随从武器", "Palico Weapon"),
    palicoArmor: l("随从防具", "Palico Armor"),
    kinsect: l("猎虫", "Kinsect"),
    pendant: l("挂件", "Pendant"),
    npc: "NPC",
    slinger: l("投射器", "Slinger"),
    voice: l("人物语音", "Voice"),
    weaponVoice: l("武器语音", "Weapon SFX"),
    plugin: l("插件", "Plugin"),
    face: l("脸型", "Face"),
    monster: l("怪物", "Monster"),
    poogie: l("噗吱猪服装", "Poogie Outfit"),
    furniture: l("家具", "Furniture"),
    playerAccessory: l("玩家附件", "Player Accessory"),
    palicoAccessory: l("随从附件", "Palico Accessory"),
  };

  return labels[modelKind] ?? modelKind;
}

function modelReplacementTitle(replacement: ModelReplacement) {
  const subKind = localizeDomainTerm(replacement.subKind);
  if (replacement.modelKind === "weapon") {
    const modelPart =
      replacement.modelPart === "accessory"
        ? l("附件模型", "Accessory Model")
        : l("主模型", "Main Model");
    return `${l("武器", "Weapon")} · ${subKind} · ${modelPart}`;
  }

  if (replacement.modelKind === "armor") {
    return replacement.modelPart === "set"
      ? l("防具套装", "Armor Set")
      : `${l("防具", "Armor")} · ${subKind}`;
  }

  return subKind || modelKindLabel(replacement.modelKind);
}

function categorySummary(mod: InstalledModSummary) {
  return mod.categories.length
    ? categoryTags(mod).map((category) => category.name).join(l("、", ", "))
    : l("未分类", "Uncategorized");
}

function categoryTags(mod: InstalledModSummary) {
  if (!mod.categories.length) {
    return [{ id: "", name: l("未分类", "Uncategorized"), parentId: null, createdAtUnixSeconds: 0 }];
  }

  return mod.categories.map((category) => {
    return {
      ...category,
      name: categoryDisplayName(category),
    };
  });
}

function categoryDisplayName(category: ModCategory) {
  const parent = category.parentId
    ? props.categories.find((candidate) => candidate.id === category.parentId)
    : null;
  const selfName = localizeCategoryName(category.name);
  return parent ? `${localizeCategoryName(parent.name)}·${selfName}` : selfName;
}

function replacementTargetLabel(replacement: ModelReplacement) {
  if (replacement.modelKind === "armor" && replacement.modelPart === "set") {
    return armorSetTargetLabel(replacement);
  }

  const displayName = replacement.displayNames[0]
    ? localizedGameText(replacement.displayNames[0])
    : "";
  if (displayName) {
    return displayName;
  }

  const gameId = replacement.gameIds[0];
  return gameId ? l(`游戏 ID ${gameId}`, `Game ID ${gameId}`) : replacement.modelId;
}

function armorSetTargetLabel(replacement: ModelReplacement) {
  return armorTargetDisplayLabel(
    replacement.displayNames,
    replacement.modelId,
    localizedGameText,
  );
}

function associationLabel(replacement: ModelReplacement) {
  const armorNames = replacement.associations
    .filter((association) => association.modelKind === "armor")
    .map((association) =>
      association.displayNames[0]
        ? localizedGameText(association.displayNames[0])
        : association.modelId,
    );
  return armorNames.length
    ? l(`关联防具：${armorNames.join("、")}`, `Linked Armor: ${armorNames.join(", ")}`)
    : "";
}

function replacementSummary(mod: InstalledModSummary) {
  return mod.modelReplacements.slice(0, 2).map((replacement) => {
    return `${modelKindLabel(replacement.modelKind)} · ${replacementTargetLabel(replacement)}`;
  });
}

function remainingReplacementCount(mod: InstalledModSummary) {
  return Math.max(mod.modelReplacements.length - 2, 0);
}

function hasRemappableTarget(mod: InstalledModSummary) {
  const supportedKinds = new Set(["weapon", "armor", "palicoArmor", "slinger", "hair"]);
  return mod.originalModelReplacements.some((replacement) => supportedKinds.has(replacement.modelKind));
}

/**
 * 按影响范围精简武器特效摘要：区分单把武器（专属）、同类武器（如全太刀）与全武器全局特效；
 * 仅存在武器 EFX 资源而无 EPV 时兜底提示“武器特效资源”，避免纯 EFX 替换类 MOD 漏显示。
 */
function effectRecognitionSummary(mod: InstalledModSummary): string | null {
  const summary = mod.effectRecognition;
  const parts: string[] = [];
  if (summary.localEpvCount) parts.push(l("专属", "Dedicated"));
  if (summary.globalEpvCount) {
    const kinds = (summary.globalWeaponKinds?.filter(Boolean) ?? []).map((kind) =>
      localizeDomainTerm(kind),
    );
    parts.push(
      kinds.length
        ? l(`全${kinds.join("/")}`, `All ${kinds.join("/")}`)
        : l("全同类武器", "All same-class weapons"),
    );
  }

  const sharedEffects: string[] = [];
  if (summary.criticalEffectCount) sharedEffects.push(l("会心", "Crit"));
  if (summary.sharedHitEffectCount) sharedEffects.push(l("命中", "Hit"));
  if (summary.guardEffectCount) sharedEffects.push(l("格挡", "Guard"));
  if (summary.bounceEffectCount) sharedEffects.push(l("弹刀", "Bounce"));
  if (sharedEffects.length) {
    parts.push(l(`全局${sharedEffects.join("/")}`, `Global ${sharedEffects.join("/")}`));
  }

  if (!parts.length && summary.localEffectAssetCount) {
    parts.push(l("武器特效资源", "Weapon VFX assets"));
  }

  return parts.length ? l(`特效：${parts.join(" · ")}`, `VFX: ${parts.join(" · ")}`) : null;
}

function isEditing(mod: InstalledModSummary, field: EditableField) {
  return editingCell.value?.modId === mod.id && editingCell.value.field === field;
}

function persistedDraftValue(mod: InstalledModSummary, field: EditableField) {
  if (field === "name") {
    return mod.name;
  }

  return mod.note;
}

function draftValue(mod: InstalledModSummary, field: EditableField) {
  const draft = drafts[mod.id];
  if (field === "name") {
    return draft?.displayName ?? persistedDraftValue(mod, field);
  }

  return draft?.note ?? persistedDraftValue(mod, field);
}

function setDraftValue(mod: InstalledModSummary, field: EditableField, event: Event) {
  const value = (event.target as HTMLInputElement).value;
  const draft = (drafts[mod.id] ??= {});

  if (field === "name") {
    draft.displayName = value;
  } else {
    draft.note = value;
  }
}

async function beginEditing(mod: InstalledModSummary, field: EditableField) {
  if (isRowActionDisabled()) {
    return;
  }

  const draft = (drafts[mod.id] ??= {});
  if (field === "name" && draft.displayName === undefined) {
    draft.displayName = persistedDraftValue(mod, field);
  }
  if (field === "note" && draft.note === undefined) {
    draft.note = persistedDraftValue(mod, field);
  }

  editingCell.value = { modId: mod.id, field };
  await nextTick();
  const input = editingInputs.value[0];
  input?.focus();
  const valueLength = input?.value.length ?? 0;
  input?.setSelectionRange(valueLength, valueLength);
}

function clearDraftField(mod: InstalledModSummary, field: EditableField) {
  const draft = drafts[mod.id];
  if (!draft) {
    return;
  }

  if (field === "name") {
    delete draft.displayName;
  } else {
    delete draft.note;
  }

  if (draft.displayName === undefined && draft.note === undefined) {
    delete drafts[mod.id];
  }
}

function cancelEditing(mod: InstalledModSummary, field: EditableField) {
  clearDraftField(mod, field);
  if (isEditing(mod, field)) {
    editingCell.value = null;
  }
}

function commitEditing(mod: InstalledModSummary, field: EditableField) {
  if (!isEditing(mod, field)) {
    return;
  }

  const value = draftValue(mod, field);
  const persistedValue = persistedDraftValue(mod, field);
  editingCell.value = null;

  if (field === "name" && !value.trim()) {
    clearDraftField(mod, field);
    return;
  }

  if (value.trim() === persistedValue.trim()) {
    clearDraftField(mod, field);
    return;
  }

  const patch =
    field === "name"
      ? { displayName: value.trim() === mod.originalName.trim() ? "" : value }
      : { note: value };
  emit("updateMetadata", mod, patch);
}

function toggleCategory(mod: InstalledModSummary, categoryId: string) {
  const isSelected = !mod.categoryIds.includes(categoryId);
  const categoryIds = new Set(mod.categoryIds);
  if (isSelected) {
    categoryIds.add(categoryId);
  } else {
    categoryIds.delete(categoryId);
  }
  emit("updateMetadata", mod, { categoryIds: [...categoryIds] });
}

function clearCategories(mod: InstalledModSummary) {
  if (!mod.categoryIds.length) {
    return;
  }
  emit("updateMetadata", mod, { categoryIds: [] });
}

function createCategory(mod: InstalledModSummary) {
  editingCategoryModId.value = "";
  emit("createCategory", mod);
}

function updatePointerReorderTarget(event: PointerEvent) {
  const reorderState = pointerReorderState.value;
  if (!reorderState || reorderState.pointerId !== event.pointerId) {
    return;
  }

  const row = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLTableRowElement>(
    "tr[data-library-item-key]",
  );
  const targetItemKey = row?.dataset.libraryItemKey ?? "";
  if (!row || !targetItemKey || targetItemKey === reorderState.sourceItemKey) {
    reorderState.targetItemKey = "";
    reorderState.targetModIds = [];
    dropTargetItemKey.value = "";
    reorderIndicatorTop.value = null;
    return;
  }

  const itemRows = [...(modTableScroll.value?.querySelectorAll<HTMLTableRowElement>(
    "tr[data-library-item-key]",
  ) ?? [])].filter((candidate) => candidate.dataset.libraryItemKey === targetItemKey);
  const firstBounds = itemRows[0]?.getBoundingClientRect() ?? row.getBoundingClientRect();
  const lastBounds = itemRows[itemRows.length - 1]?.getBoundingClientRect() ?? firstBounds;
  const scrollBounds = modTableScroll.value?.getBoundingClientRect();
  reorderState.targetItemKey = targetItemKey;
  reorderState.targetModIds = libraryItemModIds(targetItemKey);
  reorderState.placeAfter = event.clientY >= (firstBounds.top + lastBounds.bottom) / 2;
  dropTargetItemKey.value = targetItemKey;
  reorderIndicatorTop.value = scrollBounds
    ? Math.round(
        (reorderState.placeAfter ? lastBounds.bottom : firstBounds.top) -
          scrollBounds.top +
          (modTableScroll.value?.scrollTop ?? 0),
      )
    : null;
}

function startPointerReordering(itemKey: string, modIds: string[], event: PointerEvent) {
  if (!props.canReorder || isRowActionDisabled() || event.button !== 0) {
    return;
  }

  const dragHandle = event.currentTarget as HTMLElement;
  dragHandle.setPointerCapture(event.pointerId);
  draggedItemKey.value = itemKey;
  dropTargetItemKey.value = "";
  pointerReorderState.value = {
    sourceItemKey: itemKey,
    sourceModIds: modIds,
    pointerId: event.pointerId,
    targetItemKey: "",
    targetModIds: [],
    placeAfter: false,
  };
}

function trackPointerReordering(event: PointerEvent) {
  if (!pointerReorderState.value || pointerReorderState.value.pointerId !== event.pointerId) {
    return;
  }

  event.preventDefault();
  updatePointerReorderTarget(event);
}

function clearPointerReordering() {
  draggedItemKey.value = "";
  dropTargetItemKey.value = "";
  pointerReorderState.value = null;
  reorderIndicatorTop.value = null;
}

function finishPointerReordering(event: PointerEvent) {
  if (!pointerReorderState.value || pointerReorderState.value.pointerId !== event.pointerId) {
    return;
  }

  updatePointerReorderTarget(event);
  const reorderState = pointerReorderState.value;
  if (!reorderState) {
    return;
  }

  const dragHandle = event.currentTarget as HTMLElement;
  if (dragHandle.hasPointerCapture(event.pointerId)) {
    dragHandle.releasePointerCapture(event.pointerId);
  }

  if (reorderState.sourceModIds.length && reorderState.targetModIds.length) {
    emit(
      "reorder",
      reorderState.sourceModIds,
      reorderState.targetModIds,
      reorderState.placeAfter,
    );
  }
  clearPointerReordering();
}

function cancelPointerReordering(event: PointerEvent) {
  if (pointerReorderState.value?.pointerId !== event.pointerId) {
    return;
  }

  clearPointerReordering();
}

function isEditingCategory(mod: InstalledModSummary) {
  return editingCategoryModId.value === mod.id;
}

function beginCategoryEditing(mod: InstalledModSummary) {
  if (isRowActionDisabled()) {
    return;
  }

  editingCategoryGroupId.value = "";
  editingCategoryModId.value = editingCategoryModId.value === mod.id ? "" : mod.id;
}

function closeCategoryMenuWhenFocusLeaves(mod: InstalledModSummary, event: FocusEvent) {
  const categoryEditor = event.currentTarget as HTMLElement;
  requestAnimationFrame(() => {
    if (!categoryEditor.contains(document.activeElement) && isEditingCategory(mod)) {
      editingCategoryModId.value = "";
    }
  });
}

function toggleDetails(modId: string) {
  const nextExpandedIds = new Set(expandedModIds.value);
  if (nextExpandedIds.has(modId)) {
    nextExpandedIds.delete(modId);
  } else {
    nextExpandedIds.add(modId);
  }
  expandedModIds.value = nextExpandedIds;
}

function isExpanded(modId: string) {
  return expandedModIds.value.has(modId);
}

function isRowActionDisabled() {
  return Boolean(
    props.activeBatchAction ||
      props.activeModAction ||
      props.metadataSavingModId ||
      props.reorderingModId ||
      props.updatingBranchGroups ||
      props.capturingStudioModId ||
      props.studioBatchProgress?.running,
  );
}

function conflictPartnerSummary(mod: InstalledModSummary) {
  const partners = props.conflictPartnerNames[mod.id] ?? [];
  if (!partners.length) {
    return l("存在启用中的文件冲突", "Active file conflict detected");
  }

  const visiblePartners = partners.slice(0, 2);
  const remainingCount = partners.length - visiblePartners.length;
  return remainingCount > 0
    ? l(
        `与 ${visiblePartners.join("、")} 等 ${partners.length} 个 MOD 存在启用冲突`,
        `Conflicts with ${visiblePartners.join(", ")} and ${remainingCount} other MODs`,
      )
    : l(
        `与 ${visiblePartners.join("、")} 存在启用冲突`,
        `Conflicts with ${visiblePartners.join(", ")}`,
      );
}

watch(
  () => props.metadataSavingModId,
  (currentModId, previousModId) => {
    if (previousModId && !currentModId && props.metadataErrorModId !== previousModId) {
      delete drafts[previousModId];
    }
  },
);

watch(
  () => props.mods.map((mod) => mod.id).join("\u0000"),
  () => {
    // 批量选择只作用于当前筛选结果；隐藏项不会在用户看不到时继续被选中。
    const visibleIds = new Set(props.mods.map((mod) => mod.id));
    setSelectedModIds([...selectedModIds.value].filter((modId) => visibleIds.has(modId)));
  },
);
</script>

<template>
  <div v-if="props.mods.length" class="mod-table-region">
    <div class="batch-toolbar">
      <label class="batch-selection-summary">
        <input
          type="checkbox"
          :checked="allVisibleModsSelected"
          :indeterminate="someVisibleModsSelected"
          :disabled="isRowActionDisabled()"
          @change="toggleAllVisibleMods"
        />
        <span>
          {{
            selectedMods.length
              ? l(`已选择 ${selectedMods.length} 项`, `${selectedMods.length} selected`)
              : l("选择当前结果", "Select visible")
          }}
        </span>
      </label>
      <div class="batch-actions">
        <div class="view-mode-switch" role="group" :aria-label="l('MOD 库查看模式', 'MOD Library view mode')">
          <button
            type="button"
            class="view-mode-btn"
            :class="{ active: viewMode === 'list' }"
            :aria-pressed="viewMode === 'list'"
            :title="l('列表模式', 'List view')"
            @click="setViewMode('list')"
          >
            <UiIcon name="list" />
            <span>{{ l("列表", "List") }}</span>
          </button>
          <button
            type="button"
            class="view-mode-btn"
            :class="{ active: viewMode === 'grid' }"
            :aria-pressed="viewMode === 'grid'"
            :title="l('图标模式', 'Grid view')"
            @click="setViewMode('grid')"
          >
            <UiIcon name="grid" />
            <span>{{ l("图标", "Grid") }}</span>
          </button>
        </div>
        <button
          v-if="viewMode === 'grid'"
          type="button"
          class="preview-first-toggle"
          :class="{ active: previewFirst }"
          :aria-pressed="previewFirst"
          :title="l('开启后，有实机封面的 MOD 会优先排在前面', 'Sort MODs with captured covers first')"
          @click="togglePreviewFirst"
        >
          <span class="preview-first-dot" aria-hidden="true"></span>
          <span>{{ l("带预览优先", "Covers first") }}</span>
        </button>
        <button
          type="button"
          class="batch-action-button"
          :disabled="!selectedDisabledMods.length || isRowActionDisabled()"
          :title="l('按当前表格顺序启用；后处理的冲突 MOD 优先级更高', 'Enable in table order; later conflicting MODs take higher priority')"
          @click="$emit('batchEnable', selectedDisabledMods)"
        >
          {{ l(`启用 ${selectedDisabledMods.length} 项`, `Enable (${selectedDisabledMods.length})`) }}
        </button>
        <button
          type="button"
          class="batch-action-button"
          :disabled="!selectedEnabledMods.length || isRowActionDisabled()"
          @click="$emit('batchDisable', selectedEnabledMods)"
        >
          {{ l(`禁用 ${selectedEnabledMods.length} 项`, `Disable (${selectedEnabledMods.length})`) }}
        </button>
        <button
          type="button"
          class="batch-action-button"
          :disabled="selectedMods.length < 2 || isRowActionDisabled()"
          @click="$emit('createBranchGroup', selectedMods)"
        >
          {{ l("创建分支组", "Group variants") }}
        </button>
        <button
          type="button"
          class="batch-action-button"
          :disabled="!selectedGroupedMods.length || isRowActionDisabled()"
          @click="$emit('ungroupMods', selectedGroupedMods)"
        >
          {{ l("移出分支组", "Ungroup") }}
        </button>
        <button
          type="button"
          class="batch-action-button studio-capture-batch-btn"
          v-if="selectedArmorCaptureMods.length"
          :disabled="isRowActionDisabled()"
          :title="l('在运行中的 MHW 选档界面依次换装并拍摄选中防具的高清实机立绘封面', 'Automatically equip and capture HD in-game covers for selected armor MODs on the MHW save-select screen')"
          @click="$emit('batchCaptureStudioCovers', selectedArmorCaptureMods, false)"
        >
          <UiIcon name="camera" />
          <span>{{ l(`拍实机封面 ${selectedArmorCaptureMods.length} 项`, `Capture covers (${selectedArmorCaptureMods.length})`) }}</span>
        </button>
        <button
          type="button"
          class="batch-action-button danger"
          :disabled="!selectedMods.length || isRowActionDisabled()"
          @click="$emit('batchUninstall', selectedMods)"
        >
          {{ l(`卸载 ${selectedMods.length} 项`, `Uninstall (${selectedMods.length})`) }}
        </button>
        <button
          v-if="selectedMods.length"
          type="button"
          class="batch-clear-button"
          :disabled="isRowActionDisabled()"
          @click="clearSelection"
        >
          {{ l("清空选择", "Clear") }}
        </button>
      </div>
    </div>

    <div v-if="studioBatchRunning && props.studioBatchProgress" class="studio-batch-banner">
      <div class="studio-batch-banner-top">
        <div class="studio-batch-banner-info">
          <UiIcon name="loader" class="spinning-icon" />
          <strong>
            {{
              l(
                `正在批量实机拍封面（${props.studioBatchProgress.completed} / ${props.studioBatchProgress.total}，${studioBatchPercent}%）`,
                `Capturing in-game covers (${props.studioBatchProgress.completed} / ${props.studioBatchProgress.total}, ${studioBatchPercent}%)`,
              )
            }}
          </strong>
          <span v-if="props.studioBatchProgress.currentModName" class="studio-batch-current-name">
            · {{ props.studioBatchProgress.currentModName }}
          </span>
        </div>
        <div class="studio-batch-banner-right">
          <span class="studio-batch-counters">
            {{
              l(
                `成功 ${props.studioBatchProgress.succeeded} · 跳过 ${props.studioBatchProgress.skipped} · 失败 ${props.studioBatchProgress.failed}`,
                `OK ${props.studioBatchProgress.succeeded} · Skipped ${props.studioBatchProgress.skipped} · Failed ${props.studioBatchProgress.failed}`,
              )
            }}
          </span>
          <button
            type="button"
            class="studio-batch-cancel-btn"
            @click="$emit('cancelStudioBatchCapture')"
          >
            {{ l("中止并回滚", "Abort & Restore") }}
          </button>
        </div>
      </div>
      <div class="studio-batch-track">
        <div class="studio-batch-fill" :style="{ width: `${studioBatchPercent}%` }"></div>
      </div>
      <p v-if="props.studioBatchProgress.lastError" class="studio-batch-last-error">
        {{ props.studioBatchProgress.lastError }}
      </p>
    </div>

    <div v-if="viewMode === 'grid'" class="mod-icon-grid-scroll">
      <div class="mod-icon-grid">
        <article
          v-for="card in iconGridCards"
          :key="card.key"
          :ref="(el) => bindIconCardLazyHd(el as Element | null, card.cover?.modId ?? null)"
          class="mod-icon-card"
          :class="{
            'is-enabled': card.enabled,
            'is-selected': card.checked,
            'has-conflict': card.hasConflict,
          }"
          @click="openIconCardDetail(card)"
        >
          <div class="mod-icon-cover">
            <img
              v-if="card.cover"
              :src="iconCardCoverSrc(card)"
              :alt="card.title"
              class="mod-icon-cover-img"
              loading="lazy"
            />
            <div v-else class="mod-icon-cover-placeholder">
              <UiIcon
                :name="isArmorStudioCaptureEligible(card.mod) ? 'gallery' : 'layers'"
                class="placeholder-icon"
              />
              <span class="placeholder-title">{{ card.title }}</span>
            </div>

            <label
              class="mod-icon-checkbox"
              :aria-label="l(`选择 ${card.title}`, `Select ${card.title}`)"
              @click.stop
            >
              <input
                type="checkbox"
                :checked="card.checked"
                :indeterminate="card.indeterminate"
                :disabled="isRowActionDisabled()"
                @change="toggleIconCardSelection(card, $event)"
              />
            </label>

            <span v-if="card.branchGroup" class="mod-icon-branch-badge">
              {{ l(`分支 · ${card.branchMods.length}`, `Variants · ${card.branchMods.length}`) }}
            </span>
          </div>

          <div class="mod-icon-footer">
            <button
              type="button"
              class="mod-icon-power-btn"
              :class="{
                enabled: card.enabled,
                busy: isIconCardToggling(card),
              }"
              :disabled="isRowActionDisabled()"
              :aria-pressed="card.enabled"
              :aria-label="
                card.enabled
                  ? l(`禁用 ${card.title}`, `Disable ${card.title}`)
                  : l(`启用 ${card.title}`, `Enable ${card.title}`)
              "
              :title="
                card.enabled
                  ? l('已启用，点击禁用', 'Enabled — click to disable')
                  : l('未启用，点击启用', 'Disabled — click to enable')
              "
              @click.stop="toggleIconCardEnabled(card)"
            >
              <UiIcon v-if="isIconCardToggling(card)" class="spinning-icon" name="loader" />
              <UiIcon v-else name="power" />
            </button>
            <div class="mod-icon-title" :title="card.title">
              {{ card.title }}
            </div>
          </div>
        </article>
      </div>
    </div>

    <div v-else ref="modTableScroll" class="mod-table-scroll">
      <div
        v-if="reorderIndicatorTop !== null"
        class="reorder-indicator"
        :style="{ top: `${reorderIndicatorTop}px` }"
        aria-hidden="true"
      ></div>
      <table class="mod-table">
        <colgroup>
          <col class="status-column" />
          <col class="selection-column" />
          <col class="index-column" />
          <col class="name-column" />
          <col class="category-column" />
          <col class="replacement-column" />
          <col class="note-column" />
          <col class="actions-column" />
        </colgroup>
        <thead>
          <tr>
            <th scope="col">{{ l("启用", "On") }}</th>
            <th scope="col" class="selection-heading">
              <input
                type="checkbox"
                :checked="allVisibleModsSelected"
                :indeterminate="someVisibleModsSelected"
                :disabled="isRowActionDisabled()"
                :aria-label="l('选择当前显示的全部 MOD', 'Select all visible MODs')"
                :title="l('选择当前显示的全部 MOD', 'Select all visible MODs')"
                @change="toggleAllVisibleMods"
              />
            </th>
            <th scope="col">{{ l("序号", "#") }}</th>
            <th scope="col">{{ l("名称", "Name") }}</th>
            <th scope="col">{{ l("分类", "Category") }}</th>
            <th scope="col">{{ l("替换信息", "Replaces") }}</th>
            <th scope="col">{{ l("备注", "Note") }}</th>
            <th scope="col">{{ l("操作", "Actions") }}</th>
          </tr>
        </thead>
      <tbody>
        <template v-for="(mod, index) in props.mods" :key="mod.id">
          <tr
            v-if="branchGroupForMod(mod) && isFirstVisibleBranch(mod, index)"
            class="branch-group-row"
            :class="{
              'is-selected': branchGroupSelectionState(branchGroupForRow(mod)).checked,
              'has-conflict': branchGroupMembers(branchGroupForRow(mod)).some((branch) => props.conflictingModIds.has(branch.id)),
              'is-dragging': draggedItemKey === libraryItemKeyForMod(mod),
              'is-drop-target': dropTargetItemKey === libraryItemKeyForMod(mod),
            }"
            :data-library-item-key="libraryItemKeyForMod(mod)"
          >
            <td class="mod-status branch-group-status">
              <button
                type="button"
                class="branch-group-toggle"
                :class="{ expanded: expandedBranchGroupIds.has(branchGroupForRow(mod).id) }"
                :aria-expanded="expandedBranchGroupIds.has(branchGroupForRow(mod).id)"
                :aria-label="expandedBranchGroupIds.has(branchGroupForRow(mod).id) ? l('收起分支组', 'Collapse variant group') : l('展开分支组', 'Expand variant group')"
                :data-tooltip="expandedBranchGroupIds.has(branchGroupForRow(mod).id) ? l('收起分支', 'Collapse') : l('展开分支', 'Expand')"
                @click="toggleBranchGroup(branchGroupForRow(mod))"
              >
                <UiIcon
                  name="chevron"
                  class="branch-group-chevron"
                  :class="{ expanded: expandedBranchGroupIds.has(branchGroupForRow(mod).id) }"
                />
              </button>
            </td>
            <td class="mod-selection">
              <input
                type="checkbox"
                :checked="branchGroupSelectionState(branchGroupForRow(mod)).checked"
                :indeterminate="branchGroupSelectionState(branchGroupForRow(mod)).indeterminate"
                :disabled="isRowActionDisabled()"
                :aria-label="l(`选择分支组 ${branchGroupForRow(mod).name}`, `Select variant group ${branchGroupForRow(mod).name}`)"
                @change="toggleBranchGroupSelection(branchGroupForRow(mod), $event)"
              />
            </td>
            <td class="mod-index">
              <span class="mod-index-content">
                <span class="mod-index-number">{{ libraryItemIndex(index) }}</span>
                <button
                  v-if="props.canReorder"
                  type="button"
                  class="drag-handle"
                  :aria-label="l('拖拽调整分支组顺序', 'Drag to reorder variant group')"
                  :title="l('拖拽调整分支组顺序', 'Drag to reorder variant group')"
                  @pointerdown.prevent="startPointerReordering(libraryItemKeyForMod(mod), branchGroupForRow(mod).modIds, $event)"
                  @pointermove="trackPointerReordering"
                  @pointerup="finishPointerReordering"
                  @pointercancel="cancelPointerReordering"
                >
                  <UiIcon name="grip" aria-hidden="true" />
                </button>
              </span>
            </td>
            <td class="mod-name branch-group-name-cell">
              <div class="branch-group-title">
                <input
                  v-if="editingBranchGroupId === branchGroupForRow(mod).id"
                  v-model="branchGroupNameDraft"
                  :data-branch-group-input="branchGroupForRow(mod).id"
                  class="branch-group-name-input"
                  maxlength="120"
                  @blur="commitBranchGroupRename(branchGroupForRow(mod))"
                  @keydown.enter.prevent="commitBranchGroupRename(branchGroupForRow(mod))"
                  @keydown.esc.prevent="editingBranchGroupId = ''"
                />
                <button
                  v-else
                  type="button"
                  class="branch-group-name"
                  :disabled="isRowActionDisabled()"
                  :title="l('点击修改分支组名称', 'Click to rename variant group')"
                  @click="beginBranchGroupRename(branchGroupForRow(mod))"
                >
                  {{ branchGroupForRow(mod).name }}
                </button>
                <span class="branch-group-label">{{ l("分支组", "Group") }}</span>
              </div>
            </td>
            <td class="mod-category branch-group-category">
              <div
                class="category-editor"
                @focusout="closeBranchGroupCategoryMenuWhenFocusLeaves(branchGroupForRow(mod), $event)"
              >
                <button
                  type="button"
                  class="category-tag-button"
                  :class="{ active: editingCategoryGroupId === branchGroupForRow(mod).id }"
                  :disabled="isRowActionDisabled()"
                  :title="branchGroupCategoryTags(branchGroupForRow(mod)).map((tag) => tag.name).join(l('、', ', ')) || l('未分类', 'Uncategorized')"
                  :aria-label="l(`编辑分支组分类：${branchGroupForRow(mod).name}`, `Edit group categories: ${branchGroupForRow(mod).name}`)"
                  :aria-expanded="editingCategoryGroupId === branchGroupForRow(mod).id"
                  @click="beginBranchGroupCategoryEditing(branchGroupForRow(mod))"
                >
                  <template v-if="branchGroupCategoryTags(branchGroupForRow(mod)).length">
                    <span
                      v-for="category in branchGroupCategoryTags(branchGroupForRow(mod))"
                      :key="category.id"
                      class="category-tag"
                    >
                      {{ category.name }}
                    </span>
                  </template>
                  <span v-else class="category-tag unknown-category-tag">{{ l("未分类", "Uncategorized") }}</span>
                </button>

                <div
                  v-if="editingCategoryGroupId === branchGroupForRow(mod).id"
                  class="category-menu"
                  @keydown.esc="editingCategoryGroupId = ''"
                >
                  <button
                    v-for="category in props.categories"
                    :key="category.id"
                    type="button"
                    class="category-option"
                    role="checkbox"
                    :aria-checked="
                      branchGroupCategorySelectionState(branchGroupForRow(mod), category.id).indeterminate
                        ? 'mixed'
                        : branchGroupCategorySelectionState(branchGroupForRow(mod), category.id).checked
                    "
                    :disabled="isRowActionDisabled()"
                    @click="toggleBranchGroupCategory(branchGroupForRow(mod), category.id)"
                  >
                    <span
                      class="category-checkbox"
                      :class="{
                        checked: branchGroupCategorySelectionState(branchGroupForRow(mod), category.id).checked,
                        mixed: branchGroupCategorySelectionState(branchGroupForRow(mod), category.id).indeterminate,
                      }"
                      aria-hidden="true"
                    ></span>
                    <span>{{ categoryDisplayName(category) }}</span>
                  </button>
                  <p v-if="!props.categories.length" class="empty-category-options">{{ l("暂无分类", "No categories") }}</p>
                  <div class="category-menu-actions">
                    <button
                      type="button"
                      :disabled="!branchGroupCategoryTags(branchGroupForRow(mod)).length || isRowActionDisabled()"
                      @click="clearBranchGroupCategories(branchGroupForRow(mod))"
                    >
                      {{ l("清空分类", "Clear") }}
                    </button>
                    <button
                      type="button"
                      :disabled="isRowActionDisabled()"
                      @click="createCategoryForBranchGroup(branchGroupForRow(mod))"
                    >
                      {{ l("新建分类", "New category") }}
                    </button>
                  </div>
                </div>
              </div>
            </td>
            <td class="replacement-summary branch-group-replacements">
              <template v-if="branchGroupReplacementLabels(branchGroupForRow(mod)).length">
                <span
                  v-for="label in branchGroupReplacementLabels(branchGroupForRow(mod))"
                  :key="label"
                >
                  {{ label }}
                </span>
              </template>
              <span v-else>{{ l("未识别到游戏内替换目标", "No recognized replacement target") }}</span>
            </td>
            <td class="mod-note branch-group-counts">
              <strong>{{ l(`${branchGroupMembers(branchGroupForRow(mod)).length} 个分支`, `${branchGroupMembers(branchGroupForRow(mod)).length} variants`) }}</strong>
              <span>{{ l(`已启用 ${branchGroupMembers(branchGroupForRow(mod)).filter((branch) => branch.enabled).length} 个`, `${branchGroupMembers(branchGroupForRow(mod)).filter((branch) => branch.enabled).length} enabled`) }}</span>
            </td>
            <td class="mod-actions">
              <div class="mod-action-buttons branch-group-actions">
                <button
                  type="button"
                  class="icon-button"
                  :disabled="!branchGroupMembers(branchGroupForRow(mod)).some((branch) => branch.enabled) || isRowActionDisabled()"
                  :aria-label="l('禁用全部分支', 'Disable all variants')"
                  :data-tooltip="l('禁用全部分支', 'Disable all variants')"
                  @click="$emit('batchDisable', branchGroupMembers(branchGroupForRow(mod)).filter((branch) => branch.enabled))"
                >
                  <UiIcon name="power" />
                </button>
                <button
                  type="button"
                  class="icon-button danger-icon"
                  :disabled="isRowActionDisabled()"
                  :aria-label="l('卸载整个分支组', 'Uninstall entire variant group')"
                  :data-tooltip="l('卸载整个分支组', 'Uninstall group')"
                  @click="$emit('batchUninstall', branchGroupMembers(branchGroupForRow(mod)))"
                >
                  <UiIcon name="trash" />
                </button>
              </div>
            </td>
          </tr>
          <tr
            v-if="isBranchVisible(mod)"
            :class="{
              'is-enabled': mod.enabled,
              'is-branch': Boolean(branchGroupForMod(mod)),
              'is-branch-end': isLastVisibleBranch(mod, index),
              'is-selected': selectedModIds.has(mod.id),
              'has-conflict': props.conflictingModIds.has(mod.id),
              'is-dragging': draggedItemKey === libraryItemKeyForMod(mod),
              'is-drop-target': dropTargetItemKey === libraryItemKeyForMod(mod),
            }"
            :data-mod-id="mod.id"
            :data-library-item-key="libraryItemKeyForMod(mod)"
          >
            <td class="mod-status">
              <button
                type="button"
                class="status-button"
                :class="{
                  enabled: mod.enabled,
                  busy: props.activeModAction === mod.id,
                }"
                :disabled="isRowActionDisabled()"
                :aria-pressed="mod.enabled"
                :aria-label="
                  props.activeModAction === mod.id
                    ? l('正在更新 MOD 启用状态', 'Updating MOD status')
                    : mod.enabled
                      ? l('已启用，点击禁用 MOD', 'Enabled — click to disable MOD')
                      : l('未启用，点击启用 MOD', 'Disabled — click to enable MOD')
                "
                :title="
                  props.activeModAction === mod.id
                    ? l('正在更新', 'Updating')
                    : mod.enabled
                      ? l('已启用，点击禁用', 'Enabled — click to disable')
                      : l('未启用，点击启用', 'Disabled — click to enable')
                "
                @click="mod.enabled ? $emit('disable', mod) : $emit('enable', mod)"
              >
                <UiIcon v-if="props.activeModAction === mod.id" class="spinning-icon" name="loader" />
                <UiIcon v-else name="power" />
              </button>
            </td>

            <td class="mod-selection">
              <input
                type="checkbox"
                :checked="selectedModIds.has(mod.id)"
                :disabled="isRowActionDisabled()"
                :aria-label="l(`选择 ${mod.name}`, `Select ${mod.name}`)"
                @change="toggleModSelection(mod.id, $event)"
              />
            </td>

            <td class="mod-index">
              <span class="mod-index-content">
                <span class="mod-index-number">
                  {{ branchGroupForMod(mod) ? branchDisplayIndex(mod, index) : libraryItemIndex(index) }}
                </span>
                <button
                  v-if="props.canReorder && !branchGroupForMod(mod)"
                  type="button"
                  class="drag-handle"
                  :aria-label="l('拖拽调整 MOD 顺序', 'Drag to reorder MOD')"
                  :title="l('拖拽调整顺序', 'Drag to reorder')"
                  @pointerdown.prevent="startPointerReordering(libraryItemKeyForMod(mod), [mod.id], $event)"
                  @pointermove="trackPointerReordering"
                  @pointerup="finishPointerReordering"
                  @pointercancel="cancelPointerReordering"
                >
                  <UiIcon name="grip" aria-hidden="true" />
                </button>
              </span>
            </td>

            <td class="mod-name">
              <div class="name-editor">
                <button
                  v-if="props.studioCovers[mod.id]"
                  type="button"
                  class="studio-cover-thumb-btn"
                  :title="l(`点击查看「${mod.name}」高清实机立绘封面`, `View HD in-game cover for ${mod.name}`)"
                  :aria-label="l(`查看 ${mod.name} 实机封面`, `View cover for ${mod.name}`)"
                  @click.stop="$emit('openStudioCover', mod)"
                >
                  <img
                    :src="props.studioCovers[mod.id].thumbDataUrl"
                    :alt="mod.name"
                    class="studio-cover-thumb-img"
                    loading="lazy"
                  />
                </button>
                <input
                  v-if="isEditing(mod, 'name')"
                  ref="editingInputs"
                  :value="draftValue(mod, 'name')"
                  class="inline-editor"
                  maxlength="120"
                  :aria-label="l('MOD 显示名称', 'MOD display name')"
                  @input="setDraftValue(mod, 'name', $event)"
                  @blur="commitEditing(mod, 'name')"
                  @keydown.enter.prevent="commitEditing(mod, 'name')"
                  @keydown.esc.prevent="cancelEditing(mod, 'name')"
                />
                <button
                  v-else
                  type="button"
                  class="inline-value-button mod-name-value"
                  :disabled="isRowActionDisabled()"
                  :title="mod.name"
                  @click="beginEditing(mod, 'name')"
                >
                  {{ mod.name }}
                </button>
                <span
                  v-if="mod.partiallyOverridden"
                  class="conflict-indicator partial-override-indicator"
                  :title="l('已启用，部分文件被更高优先级 MOD 覆盖', 'Enabled, partially overridden by a higher-priority MOD')"
                  :aria-label="l('已启用，部分文件被更高优先级 MOD 覆盖', 'Enabled, partially overridden by a higher-priority MOD')"
                >
                  !
                </span>
                <span
                  v-if="props.conflictingModIds.has(mod.id)"
                  class="conflict-indicator"
                  :title="conflictPartnerSummary(mod)"
                  :aria-label="l('存在启用冲突', 'Active conflict')"
                >
                  !
                </span>
              </div>
              <p v-if="props.metadataErrorModId === mod.id" class="metadata-error">
                {{ props.metadataError }}
              </p>
            </td>

            <td class="mod-category">
              <div class="category-editor" @focusout="closeCategoryMenuWhenFocusLeaves(mod, $event)">
                <button
                  type="button"
                  class="category-tag-button"
                  :class="{ active: isEditingCategory(mod) }"
                  :disabled="isRowActionDisabled()"
                  :title="categoryTags(mod).map((tag) => tag.name).join(l('、', ', '))"
                  :aria-label="l(`编辑 MOD 分类：${categoryTags(mod).map((tag) => tag.name).join('、')}`, `Edit MOD categories: ${categoryTags(mod).map((tag) => tag.name).join(', ')}`)"
                  :aria-expanded="isEditingCategory(mod)"
                  @click="beginCategoryEditing(mod)"
                >
                  <span
                    v-for="tag in categoryTags(mod)"
                    :key="tag.id || tag.name"
                    class="category-tag"
                    :class="{ 'unknown-category-tag': !tag.id }"
                  >
                    {{ tag.name }}
                  </span>
                </button>

                <div v-if="isEditingCategory(mod)" class="category-menu" @keydown.esc="editingCategoryModId = ''">
                  <button
                    v-for="category in props.categories"
                    :key="category.id"
                    type="button"
                    class="category-option"
                    role="checkbox"
                    :aria-checked="mod.categoryIds.includes(category.id)"
                    :disabled="isRowActionDisabled()"
                    @click="toggleCategory(mod, category.id)"
                  >
                    <span
                      class="category-checkbox"
                      :class="{ checked: mod.categoryIds.includes(category.id) }"
                      aria-hidden="true"
                    ></span>
                    <span>{{ categoryDisplayName(category) }}</span>
                  </button>
                  <p v-if="!props.categories.length" class="empty-category-options">{{ l("暂无分类", "No categories") }}</p>
                  <div class="category-menu-actions">
                    <button
                      type="button"
                      :disabled="!mod.categoryIds.length || isRowActionDisabled()"
                      @click="clearCategories(mod)"
                    >
                      {{ l("清空分类", "Clear") }}
                    </button>
                    <button type="button" :disabled="isRowActionDisabled()" @click="createCategory(mod)">{{ l("新建分类", "New category") }}</button>
                  </div>
                </div>
              </div>
            </td>

            <td class="replacement-summary" :class="{ 'has-remap-entry': hasRemappableTarget(mod) }">
              <button
                v-if="hasRemappableTarget(mod)"
                type="button"
                class="replacement-entry-button"
                :disabled="isRowActionDisabled()"
                :aria-label="l('修改模型替换目标', 'Remap replacement target')"
                :title="l('修改替换目标', 'Remap target')"
                @click="$emit('manageRemap', mod)"
              >
                <span class="replacement-entry-content">
                  <span v-for="summary in replacementSummary(mod)" :key="summary">{{ summary }}</span>
                  <span v-if="remainingReplacementCount(mod)" class="replacement-more">
                    +{{ remainingReplacementCount(mod) }}
                  </span>
                </span>
                <UiIcon class="replacement-entry-icon" name="swap" />
              </button>
              <template v-else-if="mod.modelReplacements.length">
                <span v-for="summary in replacementSummary(mod)" :key="summary">{{ summary }}</span>
                <span v-if="remainingReplacementCount(mod)" class="replacement-more">
                  +{{ remainingReplacementCount(mod) }}
                </span>
              </template>
              <span v-else>{{ l("未识别到游戏内替换目标", "No recognized replacement target") }}</span>
              <small v-if="effectRecognitionSummary(mod)" class="effect-recognition-summary">
                {{ effectRecognitionSummary(mod) }}
              </small>
            </td>

            <td class="mod-note">
              <input
                v-if="isEditing(mod, 'note')"
                ref="editingInputs"
                :value="draftValue(mod, 'note')"
                class="inline-editor"
                maxlength="800"
                :aria-label="l('MOD 备注', 'MOD note')"
                @input="setDraftValue(mod, 'note', $event)"
                @blur="commitEditing(mod, 'note')"
                @keydown.enter.prevent="commitEditing(mod, 'note')"
                @keydown.esc.prevent="cancelEditing(mod, 'note')"
              />
              <button
                v-else
                type="button"
                class="inline-value-button note-value"
                :disabled="isRowActionDisabled()"
                :title="mod.note || l('添加备注', 'Add note')"
                @click="beginEditing(mod, 'note')"
              >
                {{ mod.note || l("添加备注", "Add note") }}
              </button>
            </td>

            <td class="mod-actions">
              <div class="mod-action-buttons">
                <button
                  v-if="isArmorStudioCaptureEligible(mod)"
                  type="button"
                  class="icon-button studio-camera-btn"
                  :class="{
                    busy: props.capturingStudioModId === mod.id,
                    'has-cover': Boolean(props.studioCovers[mod.id]),
                  }"
                  :disabled="isRowActionDisabled()"
                  :aria-label="
                    props.capturingStudioModId === mod.id
                      ? l('正在拍摄实机封面', 'Capturing cover')
                      : props.studioCovers[mod.id]
                        ? l('重拍实机封面', 'Retake cover')
                        : l('拍摄实机封面', 'Capture cover')
                  "
                  :data-tooltip="
                    props.capturingStudioModId === mod.id
                      ? l('正在拍摄实机封面', 'Capturing...')
                      : props.studioCovers[mod.id]
                        ? l('重拍实机封面', 'Retake cover')
                        : l('拍实机封面', 'Capture cover')
                  "
                  @click="$emit('captureStudioCover', mod)"
                >
                  <UiIcon
                    v-if="props.capturingStudioModId === mod.id"
                    class="spinning-icon"
                    name="loader"
                  />
                  <UiIcon v-else name="camera" />
                </button>
                <button
                  type="button"
                  class="icon-button"
                  :class="{ busy: props.openingModFolderId === mod.id }"
                  :disabled="isRowActionDisabled() || props.openingModFolderId === mod.id"
                  :aria-label="props.openingModFolderId === mod.id ? l('正在打开文件夹', 'Opening folder') : l('打开本地 MOD 文件夹', 'Open local MOD folder')"
                  :data-tooltip="props.openingModFolderId === mod.id ? l('正在打开文件夹', 'Opening...') : l('打开本地文件夹', 'Open folder')"
                  @click="$emit('openFolder', mod)"
                >
                  <UiIcon v-if="props.openingModFolderId === mod.id" class="spinning-icon" name="loader" />
                  <UiIcon v-else name="folder" />
                </button>
                <button
                  type="button"
                  class="icon-button"
                  :class="{ active: isExpanded(mod.id) }"
                  :disabled="isRowActionDisabled()"
                  :aria-label="isExpanded(mod.id) ? l('收起 MOD 详情', 'Collapse MOD details') : l('展开 MOD 详情', 'Expand MOD details')"
                  :data-tooltip="isExpanded(mod.id) ? l('收起详情', 'Hide details') : l('展开详情', 'Details')"
                  @click="toggleDetails(mod.id)"
                >
                  <UiIcon name="chevron" class="detail-chevron" :class="{ expanded: isExpanded(mod.id) }" />
                </button>
                <button
                  type="button"
                  class="icon-button danger-icon"
                  :class="{ busy: props.activeModAction === mod.id }"
                  :disabled="isRowActionDisabled()"
                  :aria-label="props.activeModAction === mod.id ? l('正在卸载 MOD', 'Uninstalling MOD') : l('卸载 MOD', 'Uninstall MOD')"
                  :data-tooltip="props.activeModAction === mod.id ? l('正在卸载 MOD', 'Uninstalling...') : l('卸载 MOD', 'Uninstall')"
                  @click="$emit('uninstall', mod)"
                >
                  <UiIcon name="trash" />
                </button>
              </div>
            </td>
          </tr>

          <tr
            v-if="isBranchVisible(mod) && isExpanded(mod.id)"
            class="mod-details-row"
            :class="{ 'is-branch-details': Boolean(branchGroupForMod(mod)) }"
            :data-library-item-key="libraryItemKeyForMod(mod)"
          >
            <td colspan="8" class="mod-details-cell">
              <div class="mod-details-grid">
                <section>
                  <h4>{{ l("分类", "Category") }}</h4>
                  <p>{{ categorySummary(mod) }}</p>
                </section>
                <section>
                  <h4>{{ l("原始名称", "Original Name") }}</h4>
                  <p>{{ mod.originalName }}</p>
                </section>
                <section>
                  <h4>{{ l("本地文件", "Local Files") }}</h4>
                  <p>{{ l(`${mod.fileCount} 个文件`, `${mod.fileCount} files`) }}</p>
                  <p class="detail-path">{{ mod.contentPath }}</p>
                </section>
                <section>
                  <h4>{{ l("部署根目录", "Deploy Root") }}</h4>
                  <p>{{ mod.deployRoot }}</p>
                </section>
                <section>
                  <h4>{{ l("冲突状态", "Conflict Status") }}</h4>
                  <p>
                    {{
                      mod.partiallyOverridden
                        ? l("已启用，部分文件被更高优先级 MOD 覆盖", "Enabled — some files are overridden by higher-priority MODs")
                        : props.conflictingModIds.has(mod.id)
                          ? conflictPartnerSummary(mod)
                          : l("当前没有启用冲突", "No active conflicts")
                    }}
                  </p>
                </section>
              </div>

              <section class="replacement-details">
                <div class="replacement-heading">
                  <h4>{{ l("替换目标", "Replacement Targets") }}</h4>
                  <span v-if="mod.modelRemapCount" class="remap-count">{{ l(`已改绑 ${mod.modelRemapCount}`, `Remapped ${mod.modelRemapCount}`) }}</span>
                </div>
                <ul v-if="mod.modelReplacements.length">
                  <li v-for="replacement in mod.modelReplacements" :key="`${replacement.modelKind}-${replacement.modelId}`">
                    <strong>{{ modelReplacementTitle(replacement) }}</strong>
                    <span>{{ replacementTargetLabel(replacement) }}</span>
                    <small>
                      {{
                        replacement.gameIds.length
                          ? l(`游戏 ID：${replacement.gameIds.join("、")}`, `Game ID: ${replacement.gameIds.join(", ")}`)
                          : l(`资源 ID：${replacement.modelId}`, `Asset ID: ${replacement.modelId}`)
                      }}
                    </small>
                    <small v-if="associationLabel(replacement)" class="model-association">
                      {{ associationLabel(replacement) }}
                    </small>
                  </li>
                </ul>
                <p v-else>{{ l("未识别到游戏内替换目标。", "No recognized in-game replacement targets.") }}</p>
              </section>

              <details class="file-details">
                <summary>{{ l(`文件清单（${mod.fileCount}）`, `File list (${mod.fileCount})`) }}</summary>
                <ul>
                  <li v-for="file in mod.files" :key="file.deployRelativePath">
                    {{ file.deployRelativePath }}
                  </li>
                </ul>
              </details>
            </td>
          </tr>

          <tr
            v-if="branchGroupForMod(mod) && isBranchVisible(mod) && isLastVisibleBranch(mod, index)"
            class="branch-group-separator-row"
            :data-library-item-key="libraryItemKeyForMod(mod)"
            aria-hidden="true"
          >
            <td colspan="8"></td>
          </tr>
        </template>
      </tbody>
    </table>
    </div>
  </div>
  <p v-else class="empty-table-state">
    {{
      props.installedModCount
        ? l("没有符合当前筛选条件的 MOD。", "No MODs match the current filters.")
        : l("当前没有已安装的 MOD。", "No MODs installed yet.")
    }}
  </p>
</template>

<style scoped>
.mod-table-region {
  width: 100%;
  max-width: 100%;
  margin-top: 12px;
}

.batch-toolbar {
  position: sticky;
  top: 0;
  z-index: 7;
  display: flex;
  min-height: 42px;
  gap: 12px;
  align-items: center;
  justify-content: space-between;
  padding: 8px 10px;
  border: 1px solid #dfe7e3;
  border-bottom-color: #cbd8d4;
  border-radius: 6px 6px 0 0;
  background: rgba(255, 255, 255, 0.98);
  box-shadow: 0 5px 12px rgba(28, 55, 46, 0.07);
}

.batch-selection-summary,
.batch-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}

.batch-selection-summary {
  color: #52645f;
  font-size: 0.82rem;
  font-weight: 700;
  white-space: nowrap;
}

.branch-group-row {
  border-top: 2px solid #86ad9d;
  border-bottom: 1px solid #bcd3c9 !important;
}

.branch-group-row td {
  background: #edf5f1;
}

.branch-group-row td:first-child,
.mod-table tbody tr.is-branch td:first-child,
.mod-details-row.is-branch-details td:first-child {
  box-shadow: inset 3px 0 0 #5f947f;
}

.branch-group-toggle,
.branch-group-name {
  border: 0;
  background: transparent;
  color: #214b3d;
}

.branch-group-toggle {
  display: grid;
  width: 30px;
  height: 30px;
  margin: 0 auto;
  padding: 0;
  place-items: center;
  border-radius: 4px;
  font-size: 1.1rem;
  cursor: pointer;
}

.branch-group-status {
  padding-right: 0 !important;
  padding-left: 0 !important;
}

.branch-group-chevron {
  width: 8px;
  height: 8px;
  border-right: 1.5px solid currentColor;
  border-bottom: 1.5px solid currentColor;
  transform: translateY(-2px) rotate(45deg);
}

.branch-group-chevron.expanded {
  transform: translateY(2px) rotate(225deg);
}

.branch-group-toggle:hover,
.branch-group-toggle:focus-visible {
  color: #17613f;
  background: #dbece4;
}

.branch-group-title {
  display: flex;
  gap: 7px;
  align-items: flex-start;
  min-width: 0;
}

.branch-group-name {
  min-width: 0;
  width: auto;
  max-width: 100%;
  flex: 1 1 auto;
  padding: 0;
  font-size: 0.95rem;
  font-weight: 800;
  line-height: 1.45;
  text-align: left;
  overflow-wrap: anywhere;
  white-space: normal;
}

.branch-group-label {
  flex: none;
  color: #61756f;
  font-size: 0.7rem;
  font-weight: 700;
}

.branch-group-name-input {
  width: min(420px, 100%);
}

.branch-group-actions {
  gap: 3px;
}

.mod-action-buttons.branch-group-actions {
  display: grid;
  grid-template-columns: repeat(3, 30px);
}

.branch-group-actions .icon-button:not(.danger-icon) {
  grid-column: 2;
}

.branch-group-actions .danger-icon {
  grid-column: 3;
}

.branch-group-category {
  line-height: 1.8;
  overflow-wrap: anywhere;
}

.branch-group-category .category-tag {
  display: inline-block;
  margin: 2px 3px 2px 0;
  overflow: visible;
  overflow-wrap: anywhere;
  text-overflow: clip;
  white-space: normal;
}

.category-more,
.branch-group-counts span {
  color: #61756f;
  font-size: 0.72rem;
  font-weight: 700;
}

.branch-group-replacements span {
  display: block;
  overflow-wrap: anywhere;
  white-space: normal;
}

.branch-group-counts {
  line-height: 1.35;
}

.branch-group-counts strong,
.branch-group-counts span {
  display: block;
}

.branch-group-counts strong {
  color: #334b44;
  font-size: 0.8rem;
}

.mod-table tbody tr.is-branch .mod-name {
  padding-left: 22px;
}

.mod-table tbody tr.is-branch {
  background: #f8fbf9;
}

.mod-table tbody tr.is-branch:hover {
  background: #f2f8f5;
}

.mod-details-row.is-branch-details .mod-details-cell {
  background: #f8fbf9;
}

.branch-group-separator-row td {
  height: 9px;
  padding: 0 !important;
  border-top: 2px solid #86ad9d;
  background: #ffffff;
}

.batch-selection-summary input,
.selection-heading input,
.mod-selection input {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: #24745b;
  cursor: pointer;
}

.batch-selection-summary input:disabled,
.selection-heading input:disabled,
.mod-selection input:disabled {
  cursor: not-allowed;
}

.batch-action-button,
.batch-clear-button {
  min-height: 32px;
  padding: 0 10px;
  border: 1px solid #cbd8d4;
  border-radius: 5px;
  color: #334b44;
  background: #ffffff;
  font: inherit;
  font-size: 0.78rem;
  font-weight: 700;
  cursor: pointer;
}

.batch-action-button:hover:not(:disabled),
.batch-action-button:focus-visible,
.batch-clear-button:hover:not(:disabled),
.batch-clear-button:focus-visible {
  border-color: #8cbca8;
  color: #17613f;
  background: #edf5f1;
}

.batch-action-button.danger {
  border-color: #e0c3bc;
  color: #9a392c;
}

.batch-action-button.danger:hover:not(:disabled),
.batch-action-button.danger:focus-visible {
  border-color: #c86557;
  color: #7f2e23;
  background: #fff2ef;
}

.batch-action-button:disabled,
.batch-clear-button:disabled {
  color: #8a9894;
  background: #f3f6f5;
  cursor: not-allowed;
}

.mod-table-scroll {
  position: relative;
  width: 100%;
  max-width: 100%;
  overflow: auto;
  border: 1px solid #dfe7e3;
  border-radius: 0 0 6px 6px;
  border-top: 0;
}

.mod-table {
  width: 100%;
  min-width: 900px;
  table-layout: fixed;
  border-collapse: collapse;
  background: #ffffff;
}

.status-column {
  width: 48px;
}

.selection-column {
  width: 42px;
}

.index-column {
  width: 68px;
}

.name-column {
  width: 22%;
}

.category-column {
  width: 14%;
}

.replacement-column {
  width: 27%;
}

.note-column {
  width: 12%;
}

.actions-column {
  width: 142px;
}

.mod-table th,
.mod-table td {
  padding: 10px 12px;
  color: #435650;
  font-size: 0.86rem;
  text-align: left;
  vertical-align: middle;
}

.mod-table tbody > tr:not(.mod-details-row) {
  border-bottom: 1px solid #e7eeeb;
}

.reorder-indicator {
  position: absolute;
  z-index: 4;
  right: 0;
  left: 0;
  height: 2px;
  background: #24745b;
  pointer-events: none;
}

.mod-table th {
  border-bottom: 1px solid #e7eeeb;
  color: #61756f;
  background: #f7faf8;
  font-size: 0.76rem;
  font-weight: 750;
  white-space: nowrap;
}

.mod-table th:nth-child(1),
.mod-table th:nth-child(2),
.mod-table th:nth-child(3) {
  text-align: center;
}

.mod-table tbody tr:hover:not(.mod-details-row) {
  background: #f9fcfa;
}

.mod-table tbody tr.is-selected:not(.mod-details-row),
.mod-table tbody tr.is-selected:hover:not(.mod-details-row) {
  background: #eef6f2;
}

.name-editor,
.mod-action-buttons {
  display: flex;
  align-items: center;
}

.mod-status {
  text-align: center !important;
}

.mod-status .status-button {
  margin: 0 auto;
}

.selection-heading,
.mod-selection {
  text-align: center !important;
}

.selection-heading input,
.mod-selection input {
  display: block;
  margin: 0 auto;
}

.mod-index {
  color: #72837e !important;
  text-align: center !important;
  font-variant-numeric: tabular-nums;
  padding-right: 8px !important;
  padding-left: 8px !important;
}

.mod-index-content {
  display: inline-grid;
  width: 48px;
  height: 28px;
  grid-template-columns: 24px 18px;
  column-gap: 6px;
  align-items: center;
  vertical-align: middle;
}

.mod-index-number {
  text-align: right;
}

.drag-handle {
  display: grid;
  width: 18px;
  height: 28px;
  padding: 0;
  place-items: center;
  border: 0;
  color: #83948f;
  background: transparent;
  cursor: grab;
  touch-action: none;
  user-select: none;
}

.drag-handle:active {
  cursor: grabbing;
}

.drag-handle:hover,
.drag-handle:focus-visible {
  color: #24745b;
}

.is-dragging .drag-handle,
.is-drop-target .drag-handle {
  color: #17613f;
}

.drag-handle:focus-visible {
  outline: 2px solid #8cbca8;
  outline-offset: 1px;
}

.drag-grip {
  display: grid;
  width: 8px;
  height: 13px;
  grid-template-columns: repeat(2, 3px);
  grid-template-rows: repeat(3, 3px);
  gap: 2px;
}

.drag-grip span {
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: currentColor;
}

.status-button,
.icon-button {
  position: relative;
  display: grid;
  width: 30px;
  height: 30px;
  padding: 0;
  place-items: center;
  border: 1px solid #cbd8d4;
  border-radius: 5px;
  color: #61756f;
  background: #ffffff;
  font: inherit;
  cursor: pointer;
}

.status-button {
  width: 34px;
  height: 34px;
  line-height: 1;
}

.power-symbol {
  position: relative;
  display: block;
  width: 14px;
  height: 14px;
  border: 1.8px solid currentColor;
  border-top-color: transparent;
  border-radius: 50%;
}

.power-symbol::after {
  position: absolute;
  top: -4px;
  left: 50%;
  width: 2px;
  height: 7px;
  border-radius: 1px;
  background: currentColor;
  content: "";
  transform: translateX(-50%);
}

.status-button.enabled {
  border-color: #24745b;
  color: #ffffff;
  background: #24745b;
}

.status-button:hover:not(:disabled),
.status-button:focus-visible,
.icon-button:hover:not(:disabled),
.icon-button:focus-visible,
.icon-button.active {
  border-color: #8cbca8;
  color: #17613f;
  background: #edf5f1;
}

.status-button.enabled:hover:not(:disabled),
.status-button.enabled:focus-visible {
  border-color: #17613f;
  color: #ffffff;
  background: #17613f;
}

.status-button:disabled,
.icon-button:disabled {
  color: #72837e;
  background: #f1f5f3;
  cursor: not-allowed;
}

.status-button.busy span,
.icon-button.busy span {
  animation: subtle-pulse 1.1s ease-in-out infinite;
}

.name-editor {
  min-width: 0;
  gap: 7px;
}

.inline-value-button {
  min-width: 0;
  padding: 0;
  border: 0;
  color: inherit;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: text;
}

.inline-value-button:focus-visible {
  outline: 2px solid #8cbca8;
  outline-offset: 2px;
}

.inline-value-button:disabled {
  cursor: not-allowed;
}

.mod-name-value {
  overflow-wrap: anywhere;
  color: #17211f;
  font-weight: 750;
}

.note-value {
  display: block;
  width: 100%;
  overflow: hidden;
  color: #52645f;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.inline-editor {
  width: 100%;
  min-height: 34px;
  padding: 0 9px;
  border: 1px solid #8cbca8;
  border-radius: 5px;
  color: #17211f;
  background: #ffffff;
  font: inherit;
}

.inline-editor:focus {
  outline: 2px solid #c6e0d3;
  outline-offset: 0;
}

.category-editor {
  position: relative;
}

.category-tag-button {
  display: flex;
  width: 100%;
  min-height: 34px;
  max-height: 48px;
  gap: 4px;
  padding: 0;
  overflow: hidden;
  border: 0;
  background: transparent;
  cursor: pointer;
  flex-wrap: wrap;
  align-content: center;
  text-align: left;
}

.category-tag-button:focus-visible {
  outline: 2px solid #8cbca8;
  outline-offset: 2px;
}

.category-tag-button.active {
  outline: 2px solid #8cbca8;
  outline-offset: 2px;
}

.category-tag-button:disabled {
  cursor: not-allowed;
}

.category-tag {
  max-width: 100%;
  padding: 3px 6px;
  overflow: hidden;
  border: 1px solid #b9d8ca;
  border-radius: 4px;
  color: #17613f;
  background: #edf5f1;
  font-size: 0.72rem;
  font-weight: 700;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.category-tag.unknown-category-tag {
  border-color: #d7e1dd;
  color: #72837e;
  background: #f7faf8;
}

.category-menu {
  position: absolute;
  z-index: 8;
  top: calc(100% + 6px);
  left: -8px;
  display: grid;
  width: min(240px, 70vw);
  max-height: 280px;
  overflow: auto;
  padding: 6px;
  border: 1px solid #cbd8d4;
  border-radius: 6px;
  background: #ffffff;
  box-shadow: 0 12px 30px rgba(23, 33, 31, 0.16);
}

.category-option {
  display: flex;
  width: 100%;
  min-height: 34px;
  gap: 8px;
  align-items: center;
  padding: 5px 7px;
  border: 0;
  border-radius: 4px;
  color: #334b44;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.category-option:hover {
  background: #f0f6f3;
}

.category-checkbox {
  position: relative;
  flex: 0 0 auto;
  width: 15px;
  height: 15px;
  border: 1px solid #87938f;
  border-radius: 3px;
  background: #ffffff;
}

.category-checkbox.checked,
.category-checkbox.mixed {
  border-color: #24745b;
  background: #24745b;
}

.category-checkbox.checked::after {
  position: absolute;
  top: 2px;
  left: 4px;
  width: 4px;
  height: 7px;
  border: solid #ffffff;
  border-width: 0 2px 2px 0;
  content: "";
  transform: rotate(45deg);
}

.category-checkbox.mixed::after {
  position: absolute;
  top: 6px;
  left: 3px;
  width: 7px;
  height: 2px;
  background: #ffffff;
  content: "";
}

.empty-category-options {
  margin: 0;
  padding: 8px;
  color: #72837e;
  font-size: 0.78rem;
}

.category-menu-actions {
  display: flex;
  gap: 6px;
  justify-content: space-between;
  padding: 7px 3px 1px;
  border-top: 1px solid #e7eeeb;
}

.category-menu-actions button {
  min-height: 30px;
  padding: 0 8px;
  border: 1px solid #cbd8d4;
  border-radius: 4px;
  color: #315e52;
  background: #ffffff;
  font: inherit;
  font-size: 0.74rem;
  cursor: pointer;
}

.category-menu-actions button:hover:not(:disabled) {
  border-color: #8cbca8;
  background: #edf5f1;
}

.category-menu-actions button:disabled {
  color: #9aa8a4;
  cursor: not-allowed;
}

.conflict-indicator {
  display: grid;
  width: 18px;
  height: 18px;
  flex: none;
  place-items: center;
  border: 1px solid #c76a26;
  border-radius: 50%;
  color: #9a4b16;
  background: #fff8ed;
  font-size: 0.7rem;
  font-weight: 800;
  line-height: 1;
}

.partial-override-indicator {
  border-color: #d19a45;
  color: #8a5a13;
  background: #fff8eb;
}

.metadata-error {
  margin: 5px 0 0 29px;
  color: #b42318;
  font-size: 0.74rem;
  line-height: 1.35;
}

.replacement-summary {
  color: #334b44 !important;
  line-height: 1.4;
}

.replacement-summary.has-remap-entry {
  padding: 5px 7px;
}

.replacement-entry-button {
  position: relative;
  display: grid;
  width: 100%;
  min-height: 48px;
  grid-template-columns: minmax(0, 1fr) 30px;
  gap: 8px;
  align-items: center;
  padding: 5px 7px 5px 9px;
  border: 1px solid #c9dbd4;
  border-radius: 6px;
  color: #334b44;
  background: #f8fbfa;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.replacement-entry-button:hover:not(:disabled),
.replacement-entry-button:focus-visible {
  border-color: #78a995;
  background: #edf6f2;
}

.replacement-entry-button:disabled {
  border-color: #dce5e2;
  color: #61756f;
  background: #f4f7f6;
  cursor: not-allowed;
}

.replacement-entry-content {
  min-width: 0;
}

.replacement-entry-icon {
  display: grid !important;
  width: 28px;
  height: 28px;
  place-items: center;
  border-left: 1px solid #d5e2dd;
  color: #24745b;
  font-size: 1rem;
  font-weight: 700;
}

.replacement-summary span {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.replacement-summary .replacement-more {
  display: inline;
  color: #61756f;
  font-size: 0.76rem;
  font-weight: 700;
}

.effect-recognition-summary {
  display: block;
  margin-top: 5px;
  color: #587068;
  font-size: 0.76rem;
  font-weight: 600;
  line-height: 1.35;
}

.mod-actions {
  padding-right: 6px !important;
  padding-left: 6px !important;
  white-space: nowrap;
}

.mod-action-buttons {
  gap: 3px;
  justify-content: flex-start;
}

.icon-button {
  color: #24745b;
  font-size: 0.9rem;
}

.icon-button.danger-icon {
  color: #b42318;
  font-size: 1rem;
}

.icon-button[data-tooltip]::after {
  position: absolute;
  z-index: 5;
  right: 0;
  top: calc(100% + 7px);
  display: none;
  padding: 5px 7px;
  border: 1px solid #cbd8d4;
  border-radius: 4px;
  color: #ffffff;
  background: #17211f;
  content: attr(data-tooltip);
  font-size: 0.72rem;
  font-weight: 600;
  line-height: 1.2;
  white-space: nowrap;
}

.icon-button[data-tooltip]:hover::after,
.icon-button[data-tooltip]:focus-visible::after {
  display: block;
}

.mod-details-row:hover {
  background: #ffffff;
}

.mod-details-cell {
  padding: 0 !important;
  background: #fbfdfc;
}

.mod-details-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0;
  border-bottom: 1px solid #e7eeeb;
}

.mod-details-grid section,
.replacement-details,
.file-details {
  padding: 12px;
}

.mod-details-grid section {
  min-width: 0;
  border-right: 1px solid #e7eeeb;
  border-bottom: 1px solid #e7eeeb;
}

.mod-details-grid section:nth-child(3n) {
  border-right: 0;
}

.mod-details-grid h4,
.replacement-details h4 {
  margin: 0 0 5px;
  color: #61756f;
  font-size: 0.74rem;
}

.replacement-heading {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  margin-bottom: 4px;
}

.replacement-heading h4 {
  margin: 0;
}

.remap-count {
  color: #17613f;
  font-size: 0.72rem;
  font-weight: 700;
}

.detail-icon-button {
  position: relative;
  display: inline-grid;
  width: 28px;
  height: 28px;
  margin-left: auto;
  padding: 0;
  place-items: center;
  border: 1px solid #cbd8d4;
  border-radius: 6px;
  color: #315e52;
  background: #ffffff;
  font-size: 1rem;
}

.detail-icon-button:hover:not(:disabled),
.detail-icon-button:focus-visible {
  border-color: #78a99a;
  background: #eef7f3;
}

.mod-details-grid p,
.replacement-details p {
  margin: 0;
  color: #24332f;
  font-size: 0.8rem;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.mod-details-grid .detail-command {
  min-height: 34px;
  margin-top: 8px;
  padding: 0 10px;
  border: 1px solid #b8cec5;
  border-radius: 4px;
  color: #286b55;
  background: #fff;
  font: inherit;
  font-size: 0.82rem;
  font-weight: 700;
  cursor: pointer;
}

.detail-path {
  margin-top: 4px !important;
  color: #72837e !important;
  font-size: 0.72rem !important;
}

.replacement-details {
  border-bottom: 1px solid #e7eeeb;
}

.replacement-details ul,
.file-details ul {
  display: grid;
  gap: 7px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.replacement-details li {
  display: grid;
  gap: 2px;
  padding: 8px 0;
  border-bottom: 1px solid #edf1f0;
}

.replacement-details li:last-child {
  border-bottom: 0;
}

.replacement-details strong {
  color: #24332f;
  font-size: 0.82rem;
}

.replacement-details span,
.replacement-details small {
  color: #52645f;
  font-size: 0.76rem;
  line-height: 1.4;
  overflow-wrap: anywhere;
}

.file-details {
  color: #52645f;
  font-size: 0.78rem;
}

.file-details summary {
  color: #435650;
  font-weight: 700;
  cursor: pointer;
}

.file-details ul {
  margin-top: 10px;
}

.file-details li {
  overflow-wrap: anywhere;
}

.empty-table-state {
  margin: 12px 0 0;
  padding: 20px 12px;
  border: 1px dashed #cbd8d4;
  border-radius: 6px;
  color: #61756f;
  text-align: center;
}

.spinning-icon {
  animation: icon-spin 0.8s linear infinite;
}

@keyframes icon-spin {
  to { transform: rotate(360deg); }
}

/* 表格视觉与分支层级。业务选择、拖动和行内编辑逻辑保持不变。 */
.mod-table-region {
  margin-top: 0;
}

.batch-toolbar {
  min-height: 40px;
  gap: 8px;
  padding: 6px 20px;
  border-color: var(--ui-border);
  border-radius: 0;
  background: rgba(20, 20, 22, 0.97);
  box-shadow: none;
  backdrop-filter: blur(8px);
}

.batch-selection-summary {
  color: var(--ui-muted);
  font-size: 0.77rem;
}

.batch-selection-summary input,
.selection-heading input,
.mod-selection input {
  accent-color: var(--ui-accent);
}

.batch-action-button,
.batch-clear-button {
  min-height: 28px;
  padding: 0 8px;
  border-color: var(--ui-border-strong);
  color: var(--ui-text-soft);
  background: var(--ui-surface);
  font-size: 0.74rem;
  font-weight: 570;
}

.batch-action-button:hover:not(:disabled),
.batch-action-button:focus-visible,
.batch-clear-button:hover:not(:disabled),
.batch-clear-button:focus-visible {
  border-color: #55545c;
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

.batch-action-button.danger,
.batch-action-button.danger:hover:not(:disabled) {
  border-color: rgba(232, 120, 115, 0.38);
  color: #f09d98;
  background: var(--ui-red-soft);
}

.batch-action-button:disabled,
.batch-clear-button:disabled {
  border-color: var(--ui-border);
  color: #5f5e66;
  background: #19191b;
}

.mod-table-scroll {
  border-color: var(--ui-border);
  border-radius: 0;
  background: var(--ui-canvas);
}

.mod-table {
  min-width: 980px;
  background: var(--ui-canvas);
}

.mod-table th,
.mod-table td {
  padding: 8px 9px;
  color: var(--ui-text-soft);
  font-size: 0.82rem;
}

.mod-table th {
  height: 31px;
  border-bottom-color: var(--ui-border);
  color: var(--ui-dim);
  background: #141416;
  font-size: 0.71rem;
  font-weight: 650;
  letter-spacing: 0.04em;
}

.mod-table tbody > tr:not(.mod-details-row) {
  height: 49px;
  border-bottom-color: #242429;
}

.mod-table tbody tr:hover:not(.mod-details-row) {
  background: #19191c;
}

.mod-table tbody tr.is-selected:not(.mod-details-row),
.mod-table tbody tr.is-selected:hover:not(.mod-details-row) {
  background: rgba(136, 120, 242, 0.055);
}

.mod-index,
.drag-handle,
.category-more {
  color: var(--ui-dim) !important;
}

.status-button {
  border-color: #515058;
  color: transparent;
  background: transparent;
}

.status-button.enabled {
  border-color: var(--ui-green);
  color: #101011;
  background: var(--ui-green);
}

.status-button:hover:not(:disabled) {
  border-color: var(--ui-green);
  background: var(--ui-green-soft);
}

.name-display,
.name-editor button,
.mod-name strong {
  color: #e3e2e7;
}

.conflict-indicator {
  color: var(--ui-yellow);
}

.inline-editor,
.branch-group-name-input,
.note-editor {
  border-color: var(--ui-border-strong);
  color: var(--ui-text);
  background: #171719;
}

.category-tag,
.category-tag-button,
.replacement-entry-button {
  border-color: #36353b;
  color: #b9b8c0;
  background: #202024;
}

.category-tag-button:hover:not(:disabled),
.category-tag-button.active,
.replacement-entry-button:hover:not(:disabled),
.replacement-entry-button:focus-visible {
  border-color: #4c4a55;
  color: var(--ui-text);
  background: #28272c;
}

.replacement-summary,
.replacement-summary span,
.replacement-entry-content,
.mod-note {
  color: var(--ui-muted);
}

.icon-button,
.detail-icon-button,
.detail-command {
  border-color: transparent;
  color: var(--ui-muted);
  background: transparent;
}

.icon-button:hover:not(:disabled),
.icon-button:focus-visible,
.icon-button.active,
.detail-icon-button:hover:not(:disabled),
.detail-icon-button:focus-visible,
.detail-command:hover:not(:disabled) {
  border-color: var(--ui-border-strong);
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

.icon-button.danger-icon {
  color: #c87873;
}

.icon-button[data-tooltip]::after {
  border-color: var(--ui-border-strong);
  color: var(--ui-text);
  background: #29292d;
}

.category-menu {
  z-index: 50;
  border-color: var(--ui-border-strong);
  color: var(--ui-text-soft);
  background: #222225;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.34);
}

.category-option,
.category-menu-actions {
  border-color: var(--ui-border);
  color: var(--ui-text-soft);
  background: transparent;
}

.category-option:hover,
.category-menu-actions button:hover:not(:disabled) {
  color: var(--ui-text);
  background: var(--ui-surface-hover);
}

/* 分支组统一使用一套紫色结构语义。 */
.branch-group-row {
  border-top: 1px solid rgba(136, 120, 242, 0.42);
  border-bottom-color: rgba(136, 120, 242, 0.16) !important;
}

.branch-group-row td {
  background: rgba(136, 120, 242, 0.09);
}

.branch-group-row:hover td,
.branch-group-row.is-selected td {
  background: rgba(136, 120, 242, 0.14);
}

.branch-group-row td:first-child,
.mod-table tbody tr.is-branch td:first-child,
.mod-details-row.is-branch-details td:first-child {
  box-shadow: inset 2px 0 0 var(--ui-accent);
}

.branch-group-toggle,
.branch-group-name,
.branch-group-counts strong {
  color: #ddd9ff;
}

.branch-group-toggle:hover,
.branch-group-toggle:focus-visible {
  color: #ffffff;
  background: var(--ui-accent-soft);
}

.branch-group-label {
  padding: 2px 5px;
  border: 1px solid rgba(136, 120, 242, 0.3);
  border-radius: 4px;
  color: #c9c2ff;
  background: var(--ui-accent-soft);
  font-size: 0.6rem;
}

.branch-group-counts span,
.branch-group-replacements span {
  color: var(--ui-muted);
}

.mod-table tbody tr.is-branch,
.mod-table tbody tr.is-branch:hover {
  background: rgba(136, 120, 242, 0.035);
}

.mod-table tbody tr.is-branch:hover {
  background: rgba(136, 120, 242, 0.075);
}

.mod-details-row.is-branch-details .mod-details-cell {
  background: rgba(136, 120, 242, 0.025);
}

.branch-group-separator-row td {
  height: 5px;
  border-top: 1px solid rgba(136, 120, 242, 0.34);
  background: var(--ui-canvas);
}

.mod-details-cell,
.mod-details-grid section,
.replacement-details {
  border-color: var(--ui-border);
  background: #161618;
}

.mod-details-grid h4,
.replacement-details h4,
.replacement-details strong {
  color: var(--ui-text-soft);
}

.mod-details-grid p,
.replacement-details p,
.replacement-details span,
.replacement-details small,
.detail-path,
.file-details summary {
  color: var(--ui-muted);
}

.replacement-details li {
  border-color: var(--ui-border);
}

.empty-table-state {
  margin: 14px 0 0;
  padding: 26px 12px;
  border-color: var(--ui-border-strong);
  color: var(--ui-muted);
  background: #151517;
}

.studio-cover-thumb-btn {
  flex: none;
  width: 34px;
  height: 50px;
  margin-right: 8px;
  padding: 0;
  border: 1px solid var(--ui-border-strong);
  border-radius: 5px;
  background: #141312;
  overflow: hidden;
  cursor: pointer;
  transition: transform 0.14s ease, border-color 0.14s ease, box-shadow 0.14s ease;
}

.studio-cover-thumb-btn:hover,
.studio-cover-thumb-btn:focus-visible {
  transform: scale(1.06);
  border-color: var(--ui-accent);
  box-shadow: 0 4px 12px rgba(217, 119, 87, 0.24);
}

.studio-cover-thumb-img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.studio-capture-batch-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.studio-camera-btn.has-cover {
  color: var(--ui-accent);
}

.studio-batch-banner {
  margin: 8px 0 10px;
  padding: 10px 14px;
  border: 1px solid rgba(217, 119, 87, 0.35);
  border-radius: var(--ui-radius);
  background: var(--ui-surface);
  color: var(--ui-text);
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.studio-batch-banner-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.studio-batch-banner-info {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12.5px;
  color: var(--ui-text);
  min-width: 0;
}

.studio-batch-current-name {
  color: var(--ui-accent);
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.studio-batch-banner-right {
  display: flex;
  align-items: center;
  gap: 10px;
}

.studio-batch-counters {
  font-size: 12px;
  color: var(--ui-muted);
}

.studio-batch-cancel-btn {
  padding: 4px 10px;
  border-radius: 6px;
  border: 1px solid rgba(186, 91, 81, 0.4);
  background: var(--ui-red-soft);
  color: var(--ui-red);
  font-size: 12px;
  cursor: pointer;
}

.studio-batch-cancel-btn:hover {
  background: rgba(186, 91, 81, 0.18);
}

.studio-batch-track {
  height: 6px;
  border-radius: 999px;
  background: #e7e4dc;
  overflow: hidden;
}

.studio-batch-fill {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--ui-accent), #e38c6e);
  transition: width 0.25s ease;
}

.studio-batch-last-error {
  margin: 0;
  font-size: 11.5px;
  color: var(--ui-red);
}

.view-mode-switch {
  display: inline-flex;
  align-items: center;
  padding: 2px;
  border: 1px solid var(--ui-border-strong);
  border-radius: var(--ui-radius);
  background: #ece9e1;
  gap: 2px;
}

.view-mode-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 26px;
  padding: 3px 9px;
  border: 1px solid transparent !important;
  border-radius: 4px;
  background: transparent !important;
  color: var(--ui-muted) !important;
  font: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}

.view-mode-btn:hover {
  color: var(--ui-text) !important;
  background: rgba(255, 255, 255, 0.55) !important;
}

.view-mode-btn.active {
  border-color: var(--ui-border) !important;
  background: var(--ui-surface) !important;
  color: var(--ui-text) !important;
  font-weight: 600;
  box-shadow: 0 1px 2px rgba(45, 42, 38, 0.08);
}

.view-mode-btn.active :deep(.ui-icon) {
  color: var(--ui-accent);
}

.preview-first-toggle {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 30px;
  padding: 4px 10px;
  border: 1px solid var(--ui-border-strong) !important;
  border-radius: var(--ui-radius);
  background: var(--ui-surface) !important;
  color: var(--ui-muted) !important;
  font: inherit;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}

.preview-first-toggle:hover {
  color: var(--ui-text) !important;
  background: var(--ui-surface-hover) !important;
}

.preview-first-toggle.active {
  border-color: rgba(217, 119, 87, 0.45) !important;
  background: var(--ui-accent-soft) !important;
  color: #8f472e !important;
  font-weight: 600;
}

.preview-first-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #c7c1b6;
}

.preview-first-toggle.active .preview-first-dot {
  background: var(--ui-accent);
}

.mod-icon-grid-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 14px 16px 24px;
  background: var(--ui-canvas);
}

.mod-icon-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(196px, 1fr));
  gap: 16px;
}

.mod-icon-card {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--ui-border);
  border-radius: 10px;
  background: var(--ui-surface);
  overflow: hidden;
  cursor: pointer;
  transition: transform 0.14s ease, border-color 0.14s ease, box-shadow 0.14s ease;
}

.mod-icon-card:hover {
  transform: translateY(-2px);
  border-color: var(--ui-border-strong);
  box-shadow: 0 8px 20px rgba(45, 42, 38, 0.09);
}

.mod-icon-card.is-enabled {
  border-color: rgba(154, 101, 72, 0.55);
}

.mod-icon-card.is-selected {
  border-color: var(--ui-accent);
  box-shadow: 0 0 0 2px var(--ui-accent-soft);
}

.mod-icon-card.has-conflict {
  border-color: rgba(168, 120, 45, 0.6);
}

.mod-icon-cover {
  position: relative;
  width: 100%;
  aspect-ratio: 2 / 3;
  background: #f1efe8;
  overflow: hidden;
}

.mod-icon-cover-img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
  background: #141312;
}

.mod-icon-cover-placeholder {
  width: 100%;
  height: 100%;
  padding: 16px 12px;
  background: linear-gradient(155deg, #f5f3ec 0%, #eae6dc 100%);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  text-align: center;
}

.placeholder-icon {
  width: 28px;
  height: 28px;
  color: var(--ui-dim);
  opacity: 0.8;
}

.placeholder-title {
  font-size: 12px;
  line-height: 1.45;
  color: var(--ui-text-soft);
  display: -webkit-box;
  -webkit-line-clamp: 4;
  -webkit-box-orient: vertical;
  overflow: hidden;
  word-break: break-word;
}

.mod-icon-checkbox {
  position: absolute;
  top: 8px;
  left: 8px;
  width: 16px;
  height: 16px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: var(--ui-surface);
  box-shadow: 0 1px 3px rgba(45, 42, 38, 0.24);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.mod-icon-checkbox input {
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--ui-accent);
  cursor: pointer;
}

.mod-icon-branch-badge {
  position: absolute;
  top: 7px;
  right: 7px;
  padding: 2px 7px;
  border-radius: 999px;
  border: 1px solid rgba(217, 119, 87, 0.35);
  background: rgba(255, 255, 255, 0.92);
  color: #8f472e;
  font-size: 11px;
  font-weight: 600;
}

.mod-icon-footer {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px 9px;
  border-top: 1px solid #efede7;
  background: var(--ui-surface);
  min-height: 46px;
}

.mod-icon-power-btn {
  flex: none;
  width: 26px;
  height: 26px;
  padding: 0;
  border-radius: 6px;
  border: 1px solid var(--ui-border-strong) !important;
  background: var(--ui-surface-raised) !important;
  color: var(--ui-muted) !important;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.mod-icon-power-btn :deep(.ui-icon) {
  width: 14px;
  height: 14px;
}

.mod-icon-power-btn:hover:not(:disabled) {
  border-color: var(--ui-accent) !important;
  color: var(--ui-accent) !important;
  background: var(--ui-accent-soft) !important;
}

.mod-icon-power-btn.enabled {
  border-color: rgba(154, 101, 72, 0.45) !important;
  background: var(--ui-green-soft) !important;
  color: var(--ui-green) !important;
}

.mod-icon-power-btn.enabled:hover:not(:disabled) {
  background: rgba(154, 101, 72, 0.2) !important;
  color: #7c4d34 !important;
}

.mod-icon-power-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.mod-icon-title {
  flex: 1 1 auto;
  min-width: 0;
  font-size: 12.5px;
  line-height: 1.38;
  color: var(--ui-text);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  word-break: break-word;
}

@keyframes subtle-pulse {
  50% {
    opacity: 0.4;
  }
}

@media (max-width: 980px) {
  .batch-toolbar {
    align-items: flex-start;
    flex-direction: column;
  }

  .batch-actions {
    flex-wrap: wrap;
  }
}

@media (max-width: 760px) {
  .mod-details-grid {
    grid-template-columns: 1fr;
  }

  .mod-details-grid section,
  .mod-details-grid section:nth-child(3n) {
    border-right: 0;
  }
}
</style>
