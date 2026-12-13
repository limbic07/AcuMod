import { computed, ref } from "vue";
import type { UiLanguage } from "../api/game";

const UI_LANGUAGE_STORAGE_KEY = "acumod:ui-language";

function readStoredUiLanguage(): UiLanguage {
  try {
    const raw = window.localStorage.getItem(UI_LANGUAGE_STORAGE_KEY);
    if (raw === "en" || raw === "zh-CN") {
      return raw;
    }
  } catch {
    // 忽略受限环境下的 localStorage 读取失败
  }
  return "zh-CN";
}

/** 全局响应式界面语言状态，切换后所有组件即时重渲染，无需重启。 */
export const uiLanguage = ref<UiLanguage>(readStoredUiLanguage());

export const isEnglishUi = computed(() => uiLanguage.value === "en");

export function applyUiLanguage(language: UiLanguage) {
  uiLanguage.value = language;
  if (typeof document !== "undefined") {
    document.documentElement.lang = language === "en" ? "en" : "zh-CN";
  }
  try {
    window.localStorage.setItem(UI_LANGUAGE_STORAGE_KEY, language);
  } catch {
    // 忽略写入失败
  }
}

/**
 * 轻量级双语文案辅助函数：根据当前界面语言返回简体中文或英文。
 * 在模板与脚本中直接读取响应式 uiLanguage，切换语言立即生效。
 */
export function l(zh: string, en: string): string {
  return uiLanguage.value === "en" ? en : zh;
}

export function useI18n() {
  return {
    uiLanguage,
    isEnglishUi,
    l,
    localizeCategoryName,
    localizeDomainTerm,
    localizeBackendText,
  };
}

/** Rust 自动识别分类、预设名、武器/部位/模型类型等固定领域词条的英文映射。 */
const DOMAIN_TERM_EN: Record<string, string> = {
  // 预设与状态
  默认预设: "Default Preset",
  未分类: "Uncategorized",
  未识别: "Unrecognized",
  未知: "Unknown",
  // 模型大类与分类
  武器: "Weapons",
  防具: "Armor",
  套装: "Armor Set",
  外观: "Layered Armor",
  外观防具: "Layered Armor",
  防具外观: "Layered Armor",
  发型: "Hairstyles",
  脸型: "Face",
  语音: "Voices",
  人物语音: "Character Voice",
  武器音效: "Weapon Voice / SFX",
  怪物: "Monsters",
  随从: "Palico",
  随从防具: "Palico Armor",
  随从武器: "Palico Weapon",
  艾露猫: "Palico",
  猎虫: "Kinsects",
  饰品: "Pendants",
  家具: "Room Decor",
  噗吱猪: "Poogie",
  投射器: "Slinger",
  特效: "VFX / Effects",
  插件: "Plugins",
  加载器: "Loaders",
  前置: "Framework",
  动作: "Animations",
  界面: "UI / HUD",
  音效: "Audio",
  其他: "Other",
  // 14 种武器
  大剑: "Great Sword",
  太刀: "Long Sword",
  片手剑: "Sword & Shield",
  双剑: "Dual Blades",
  大锤: "Hammer",
  狩猎笛: "Hunting Horn",
  长枪: "Lance",
  铳枪: "Gunlance",
  斩斧: "Switch Axe",
  盾斧: "Charge Blade",
  操虫棍: "Insect Glaive",
  轻弩炮: "Light Bowgun",
  重弩炮: "Heavy Bowgun",
  弓: "Bow",
  // 防具部位
  头部: "Head",
  身体: "Chest",
  腕部: "Arms",
  腰部: "Waist",
  脚部: "Legs",
  全身: "Full Set",
  // 位阶
  "下位 / 上位": "Low / High Rank",
  大师位: "Master Rank",
  特殊外观: "Special Layered",
  // 插件/加载器细分
  "AsteraLoader 加载器": "AsteraLoader",
  "AsteraLoader 插件": "AsteraLoader Plugin",
  "SharpPluginLoader (SPL)": "SharpPluginLoader (SPL)",
  "SPL (C#) 插件": "SPL (C#) Plugin",
  "Stracker's Loader": "Stracker's Loader",
  // 冲突与部署
  游戏根目录: "Game Root",
  nativePC: "nativePC",
};

/** 将内置或自动识别生成的中文分类/领域词条按当前界面语言本地化（用户自定义分类保持原名）。 */
export function localizeCategoryName(name: string): string {
  if (uiLanguage.value !== "en") return name;
  const trimmed = name.trim();
  if (DOMAIN_TERM_EN[trimmed]) return DOMAIN_TERM_EN[trimmed];
  if (trimmed.includes(" / ")) {
    return trimmed
      .split(" / ")
      .map((part) => DOMAIN_TERM_EN[part.trim()] ?? part.trim())
      .join(" / ");
  }
  return name;
}

export function localizeDomainTerm(term: string): string {
  if (uiLanguage.value !== "en") return term;
  return DOMAIN_TERM_EN[term.trim()] ?? term;
}

/** 常见 Rust 后台任务阶段名、导入原因说明与状态提示的精确英文映射。 */
const BACKEND_EXACT_EN: Record<string, string> = {
  // OperationStatusBar 后台阶段
  正在扫描狩技MOD盒子: "Scanning Legacy Mod Box",
  "正在扫描狩技 MOD 盒子": "Scanning Legacy Mod Box",
  正在导入盒子MOD: "Importing Legacy Box MODs",
  正在刷新工作区: "Refreshing Workspace",
  正在检测游戏状态: "Checking Game State",
  "正在解包并分析 MOD": "Extracting & Analyzing MODs",
  "正在导入 MOD 到本地库": "Importing MODs to Local Library",
  正在解包压缩包: "Extracting Archive",
  正在解包内嵌子压缩包: "Extracting Nested Archive",
  正在分析导入来源: "Analyzing Import Sources",
  导入分析完成: "Import Analysis Complete",
  "正在启用 MOD": "Enabling MOD",
  "正在禁用 MOD": "Disabling MOD",
  "正在卸载 MOD": "Uninstalling MOD",
  "正在批量处理 MOD": "Running Batch MOD Action",
  正在还原纯净游戏: "Restoring Clean Game",
  "正在应用 MOD 预设": "Applying MOD Preset",
  正在预览冲突顺序: "Previewing Conflict Order",
  正在应用冲突顺序: "Applying Conflict Order",
  正在保存模型改绑: "Saving Model Remap",
  正在扫描目录: "Scanning Directory",
  正在整理文件清单: "Building File List",
  "正在复制到本地 MOD 库": "Copying to Local MOD Library",
  "正在识别 MOD 内容": "Recognizing MOD Contents",
  // 导入文件分类说明
  "标准 MHW nativePC 资源文件": "Standard MHW nativePC asset file",
  "识别为 SharpPluginLoader (SPL) C# 插件文件，将自动部署到 nativePC/plugins/CSharp/":
    "Recognized as a SharpPluginLoader (SPL) C# plugin (deploys to nativePC/plugins/CSharp/)",
  "MOD 目录内的说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）":
    "Documentation, preview image, or system junk inside the MOD folder (unchecked by default)",
  "位于 MOD 内容目录之外的说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）":
    "Documentation, preview image, or system junk outside the MOD content root (unchecked by default)",
  "压缩包外层附带的说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）":
    "Extra documentation, preview image, or system junk in the outer archive (unchecked by default)",
  "外层压缩包附带的说明文档、预览图或杂项（默认不导入，如需保留可勾选）":
    "Extra documentation, preview image, or junk from the outer archive (unchecked by default)",
  "说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）":
    "Documentation, preview image, or system junk (unchecked by default)",
  "识别为 AsteraLoader 游戏根目录文件（默认一并安装到游戏根目录）":
    "Recognized as an AsteraLoader game-root file (checked by default)",
  "识别为 SharpPluginLoader (SPL) 游戏根目录文件（默认一并安装到游戏根目录）":
    "Recognized as a SharpPluginLoader (SPL) game-root file (checked by default)",
  "识别为 Stracker's Loader 游戏根目录文件（默认一并安装到游戏根目录）":
    "Recognized as a Stracker's Loader game-root file (checked by default)",
  "识别为游戏根目录前置/画质补丁文件（默认一并安装到游戏根目录）":
    "Recognized as a game-root framework / shader patch file (checked by default)",
  "位于标准 nativePC 目录之外的文件，默认不导入；如确认属于游戏根目录文件可手动勾选":
    "File outside nativePC (unchecked by default; check if it belongs in the game root)",
  "未识别到 nativePC 目录，将按游戏根目录相对路径部署（需确认根目录部署）":
    "No nativePC folder detected; deploys relative to the game root (confirmation required)",
  // 通用后台提示
  "MOD 已导入本地库。": "MOD imported to local library.",
  "未在此目录或压缩包内找到任何文件。": "No files were found in this folder or archive.",
  "所有候选分支均为空目录。": "All detected variant folders are empty.",
  "内嵌压缩包中未找到可导入的文件。": "No importable files were found inside the nested archives.",
  "仅支持文件夹或 .zip / .7z / .rar 压缩包。":
    "Only folders or .zip / .7z / .rar archives are supported.",
  "导入会话已过期或被清理，请重新拖入或选择文件。":
    "Import session expired or was cleared. Please drop or select the files again.",
};

/** 翻译 Rust 返回的常见状态、进度与提示文本（仅英文 UI 生效）。 */
export function localizeBackendText(text: string): string {
  if (uiLanguage.value !== "en" || !text) return text;
  const trimmed = text.trim();
  if (BACKEND_EXACT_EN[trimmed]) return BACKEND_EXACT_EN[trimmed];

  // 模式匹配常见带数字的后端消息
  const singleImportMatch = /^已导入「(.+)」（共 (\d+) 个文件）。$/u.exec(trimmed);
  if (singleImportMatch) {
    return `Imported "${singleImportMatch[1]}" (${singleImportMatch[2]} files).`;
  }
  const multiImportMatch = /^已导入 (\d+) 个 MOD（共 (\d+) 个文件）。$/u.exec(trimmed);
  if (multiImportMatch) {
    return `Imported ${multiImportMatch[1]} MODs (${multiImportMatch[2]} files total).`;
  }
  const nameConflictMatch = /^MOD 名称“(.+)”与 MOD 库中已有项目重名，请修改名称后再导入。$/u.exec(trimmed);
  if (nameConflictMatch) {
    return `MOD name "${nameConflictMatch[1]}" already exists in the library. Please rename it first.`;
  }
  const batchDupMatch = /^本次导入列表中存在重复名称“(.+)”，请区分名称后再导入。$/u.exec(trimmed);
  if (batchDupMatch) {
    return `Duplicate name "${batchDupMatch[1]}" within this import batch. Please use distinct names.`;
  }
  const noFilesMatch = /^“(.+)”未勾选任何要导入的文件。$/u.exec(trimmed);
  if (noFilesMatch) {
    return `"${noFilesMatch[1]}" has no files selected to import.`;
  }
  const gameRootNeedMatch = /^“(.+)”包含部署到游戏根目录的文件，请先勾选根目录部署确认。$/u.exec(trimmed);
  if (gameRootNeedMatch) {
    return `"${gameRootNeedMatch[1]}" contains game-root files. Please confirm game-root deployment first.`;
  }
  const steamErrMatch = /^无法通过 Steam 启动游戏，请确认已安装 Steam：(.+)$/u.exec(trimmed);
  if (steamErrMatch) {
    return `Could not launch the game via Steam. Make sure Steam is installed: ${steamErrMatch[1]}`;
  }
  return text;
}
