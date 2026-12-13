import fs from "node:fs";
import https from "node:https";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const REPO_OWNER = "Synthlight";
const REPO_NAME = "MHW-Editor";
const COMMIT_SHA = "a9fd86fd7dbd29fc3f85b1a2ea8ecb0f47458a94";

const repositoryRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const cacheRoot = path.resolve(
  process.argv[2] ?? path.join(repositoryRoot, "src-tauri/target/analysis/MHW-Editor-source/Assets"),
);
const modelIndexPath = path.join(
  repositoryRoot,
  "references/mhwi-data/curated/model-index.json",
);
const outputPath = path.join(
  repositoryRoot,
  "references/mhwi-data/curated/game-text-en.json",
);

const ASSET_PAIRS = [
  "ArmorData/chS_armorData.json",
  "AwakeningData/chS_awakeningData.json",
  "BountyData/chS_bountyData.json",
  "CatSkillData/chS_catSkillData.json",
  "CustomPartsData/chS_customPartsData.json",
  "FoodData/chS_foodData.json",
  "GuildCardData/Backgrounds/chS_backgroundData.json",
  "GuildCardData/Expressions/chS_expressionData.json",
  "GuildCardData/Poses/chS_poseData.json",
  "GuildCardData/Titles/chS_titles1Data.json",
  "GuildCardData/Titles/chS_titles2Data.json",
  "InsectData/chS_insectData.json",
  "ItemData/chS_itemData.json",
  "MantleData/chS_mantleData.json",
  "MonsterData/chS_monsterData.json",
  "OtomoData/chS_otomo_armorData.json",
  "OtomoData/chS_otomo_weaponData.json",
  "PendantData/chS_pendantData.json",
  "SkillData/chS_skillData.json",
  "WeaponData/chS_bow.json",
  "WeaponData/chS_c_axe.json",
  "WeaponData/chS_g_lance.json",
  "WeaponData/chS_hammer.json",
  "WeaponData/chS_hbg.json",
  "WeaponData/chS_l_sword.json",
  "WeaponData/chS_lance.json",
  "WeaponData/chS_lbg.json",
  "WeaponData/chS_rod.json",
  "WeaponData/chS_s_axe.json",
  "WeaponData/chS_sword.json",
  "WeaponData/chS_tachi.json",
  "WeaponData/chS_w_sword.json",
  "WeaponData/chS_whistle.json",
];

async function downloadText(url, attempt = 1) {
  try {
    return await new Promise((resolve, reject) => {
      const req = https.get(
        url,
        { headers: { "User-Agent": "AcuMod-GameText-Builder" }, timeout: 15000 },
        (res) => {
          if (res.statusCode && res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
            resolve(downloadText(res.headers.location, attempt));
            return;
          }
          if (res.statusCode !== 200) {
            reject(new Error(`HTTP ${res.statusCode} for ${url}`));
            return;
          }
          let data = "";
          res.setEncoding("utf8");
          res.on("data", (chunk) => {
            data += chunk;
          });
          res.on("end", () => resolve(data));
        },
      );
      req.on("timeout", () => req.destroy(new Error(`Timeout for ${url}`)));
      req.on("error", reject);
    });
  } catch (error) {
    if (attempt < 4) {
      await new Promise((r) => setTimeout(r, attempt * 600));
      return downloadText(url, attempt + 1);
    }
    throw error;
  }
}

async function ensureCachedFile(relativePosixPath) {
  const localPath = path.join(cacheRoot, ...relativePosixPath.split("/"));
  if (fs.existsSync(localPath) && fs.statSync(localPath).size > 0) {
    return localPath;
  }
  const url = `https://raw.githubusercontent.com/${REPO_OWNER}/${REPO_NAME}/${COMMIT_SHA}/Assets/${relativePosixPath}`;
  const text = await downloadText(url);
  fs.mkdirSync(path.dirname(localPath), { recursive: true });
  fs.writeFileSync(localPath, text, "utf8");
  return localPath;
}

async function ensureAllAssetsCached() {
  const allRelativePaths = ASSET_PAIRS.flatMap((chsPath) => [
    chsPath,
    chsPath.replace("/chS_", "/eng_"),
  ]);
  // 限并发 2 + 自动重试，避免 GitHub Raw 并发连接重置
  let cursor = 0;
  const workers = Array.from({ length: 2 }, async () => {
    while (cursor < allRelativePaths.length) {
      const idx = cursor++;
      await ensureCachedFile(allRelativePaths[idx]);
    }
  });
  await Promise.all(workers);
}

function pairedTextMap(chsRelativePosixPath) {
  const simplifiedPath = path.join(cacheRoot, ...chsRelativePosixPath.split("/"));
  const englishPath = path.join(
    cacheRoot,
    ...chsRelativePosixPath.replace("/chS_", "/eng_").split("/"),
  );
  const simplified = JSON.parse(fs.readFileSync(simplifiedPath, "utf8"));
  const english = JSON.parse(fs.readFileSync(englishPath, "utf8"));
  const result = new Map();

  for (const [key, simplifiedText] of Object.entries(simplified)) {
    const englishText = english[key];
    if (
      typeof simplifiedText === "string" &&
      simplifiedText.trim() &&
      typeof englishText === "string" &&
      englishText.trim()
    ) {
      result.set(simplifiedText.trim(), englishText.trim());
    }
  }
  return result;
}

function mergeMaps(paths) {
  const merged = new Map();
  const ambiguous = new Set();
  for (const relativePath of paths) {
    for (const [simplified, english] of pairedTextMap(relativePath)) {
      if (ambiguous.has(simplified)) {
        continue;
      }
      const existing = merged.get(simplified);
      if (existing && existing !== english) {
        merged.delete(simplified);
        ambiguous.add(simplified);
        continue;
      }
      merged.set(simplified, english);
    }
  }
  return merged;
}

const manualNames = new Map([
  // 投射器 / 飞翔爪
  ["通用投射器/飞翔爪", "Universal Slinger / Clutch Claw"],
  ["投射器", "Slinger"],
  ["独角仙/燕尾蝶关联投射器", "King Beetle / Butterfly Linked Slinger"],
  ["【旅团】服装关联投射器", "Brigade Layered Linked Slinger"],
  ["独角仙后/燕尾蝶男关联投射器", "Queen Beetle / Butterfly (Male) Linked Slinger"],
  ["【盛装】服装关联投射器", "Gala Suit Layered Linked Slinger"],
  ["【浴场】服装关联投射器", "Thermae Layered Linked Slinger"],
  ["【希里】服装关联投射器", "Ciri Layered Linked Slinger"],
  ["【风火轮】服装关联投射器", "Rose / Pinwheel Layered Linked Slinger"],
  // 发型（含联动与 DLC 发型）
  ["冲天炮", "Topknot"],
  ["半马尾辫", "Half Ponytail"],
  ["乱蓬松", "Messy Tousled"],
  ["中长发髻", "Medium Chignon"],
  ["火龙层次", "Rathalos Layers"],
  ["狂野飞机头", "Wild Pompadour"],
  ["鬃毛型", "Mane Style"],
  ["神秘武士", "Mystic Samurai"],
  ["流浪武士", "Wandering Samurai"],
  ["线条艺术", "Line Art"],
  ["潇洒马尾辫", "Dashing Ponytail"],
  ["妹妹头", "Bob Cut"],
  ["长波浪", "Long Waves"],
  ["松软波浪", "Fluffy Waves"],
  ["里昂", "Leon"],
  ["克莱尔", "Claire"],
  // 噗吱猪服装
  ["贝希摩斯宝宝的心情", "Bacon Behemoth"],
  ["缤纷灿烂之纯爱", "Colorful Pure Love"],
  ["鬼灯惊魂", "Spooky Lantern"],
  ["国王的新衣", "Emperor's New Duds"],
  ["海边的麦当娜", "Seaside Madonna"],
  ["回忆条纹", "Memorial Stripes"],
  ["尖端未来", "Cutting-Edge Future"],
  ["魅惑粉红", "Charming Pink"],
  ["莫古力", "Moogle"],
  ["南瓜之逆袭", "Pumpkin's Revenge"],
  ["青蛙马奇", "Hog in a Frog"],
  ["轻飘飘妖精", "Fluffy Fairy"],
  ["闪亮亮派对", "Sparkling Party"],
  ["铁壁的余温", "Ironwall Warmth"],
  ["嗡嗡嗡小蜜蜂", "Buzzing Bumblebee"],
  ["鲜蛋舞者", "Egg Dancer"],
  ["岩贼龙的心情", "Dodo-ham-a"],
  ["引人入眠的小白羊", "White Jammies"],
  ["诱发食欲的殷红", "Appetizing Crimson"],
  ["钟声绒毛大衣", "Jingle Bell Coat"],
  // 主要与营地 NPC
  ["大团长", "Commander"],
  ["原野大师", "Tracker"],
  ["剑术大师", "Huntsman"],
  ["第二期团的头领", "Second Fleet Master"],
  ["第三期团的期团长", "Third Fleet Master"],
  ["调查班队长", "Field Team Leader"],
  ["研究班队长", "Chief Botanist / Research Leader"],
  ["补给班队长", "Provisions Manager"],
  ["物资班队长", "Resource Center Chief"],
  ["技术班队长", "Tech Chief"],
  ["龙人族的猎人", "Seeker"],
  ["料理长", "Meowscular Chef"],
  ["月辰的料理长", "Grammeowster Chef"],
  ["管家", "Housekeeper"],
  ["武器店", "Armory"],
  ["月辰的武器店", "Seliana Armory"],
  ["生态研究所所长", "Chief Ecologist"],
  ["生态研究所的副所长", "Assistant Ecologist"],
  ["植生研究所所长", "Chief Botanist"],
  ["神秘炼金研究员", "Elder Melder"],
  ["月辰的神秘炼金负责人", "Seliana Elder Melder"],
  ["兽人族研究员", "Lynian Researcher"],
  ["老练的兽人族学者", "Veteran Lynian Researcher"],
  ["古代龙人", "First Wyverian"],
  ["森之古代龙人", "Forest First Wyverian"],
  ["积雪处的古代龙人", "Snowfield First Wyverian"],
  ["阳光的推荐组员", "Excitable A-Lister"],
  ["好胜的推荐组员", "Serious Handler"],
  ["热气球开发员", "Airship Engineer"],
  ["补给物资负责人", "Provisions Stockpile"],
  ["基地的补给物资负责人", "Research Base Provisions"],
  ["基地的调查资源管理负责人", "Research Base Resource Center"],
  ["月辰的补给物资负责人", "Seliana Provisions Stockpile"],
  ["月辰的船员", "Seliana Crew Member"],
  ["集会区域补给物资的人", "Gathering Hub Provisions"],
  ["集会区域的接待员", "Hub Lass"],
  ["斗技场的接待员", "Arena Lass"],
  ["活动的接待员", "Event Lass"],
  ["酒场的补给物资负责人", "Tavern Provisions"],
  ["酒场的船员", "Tavern Crew Member"],
  ["酒场的调查资源管理负责人", "Tavern Resource Center"],
  ["酒场的斗技场接待员", "Tavern Arena Lass"],
  ["酒场的活动接待员", "Tavern Event Lass"],
  ["酒场的接待员", "Tavern Hub Lass"],
  ["加工屋帮手", "Smithy Helper"],
  ["加工屋的大徒弟", "Senior Smithy Apprentice"],
  ["加工屋的徒弟", "Smithy Apprentice"],
  ["将军的部下", "Admiral's Subordinate"],
  ["负责调理的艾露猫", "Cooking Palico"],
  ["负责锅子的艾露猫", "Stew Pot Palico"],
  ["配膳艾露猫", "Serving Palico"],
  ["向导艾露猫", "Guide Palico"],
  ["研究基地的艾露猫", "Research Base Palico"],
  ["助理艾露猫", "Assistant Palico"],
  ["调查员", "Researcher"],
  ["见习调查员", "Apprentice Researcher"],
  ["孤高的鱼类调查员", "Piscine Researcher"],
  ["热情的生物调查员", "Endemic Life Researcher"],
  ["热情的生物学者", "Passionate Biologist"],
  ["性急的生物学者", "Impatient Biologist"],
  ["知性的生物学者", "Intelligent Biologist"],
  ["温和的植物学者", "Gentle Botanist"],
  ["豁达的学者", "Open-Minded Scholar"],
  ["活泼的学者", "Lively Scholar"],
  ["明朗的学者", "Cheerful Scholar"],
  ["内向的学者", "Introverted Scholar"],
  ["失踪的学者", "Missing Scholar"],
  ["阳光的学者", "Sunny Scholar"],
  ["安静的第四期团员", "Quiet Fourth Fleeter"],
  ["大姐头风格的第四期团员", "Big-Sisterly Fourth Fleeter"],
  ["冷静的第四期团员", "Calm Fourth Fleeter"],
  ["亲切的第四期团员", "Friendly Fourth Fleeter"],
  ["热血汉子的第四期团员", "Hot-Blooded Fourth Fleeter"],
  ["热衷调查的第四期团员", "Dedicated Fourth Fleeter"],
  ["士气高昂的第四期团员", "High-Spirited Fourth Fleeter"],
  ["兴奋的第四期团员", "Excited Fourth Fleeter"],
  ["兴趣多元的第四期团员", "Curious Fourth Fleeter"],
  ["野心勃勃的第四期团员", "Ambitious Fourth Fleeter"],
  ["沉稳可靠的第五期团员", "Dependable Fifth Fleeter"],
  ["处事稳当的第五期团员", "Steady Fifth Fleeter"],
  ["大哥风格的第五期团员", "Big-Brotherly Fifth Fleeter"],
  ["好强的第五期团员", "Competitive Fifth Fleeter"],
  ["急性子的第五期团员", "Hasty Fifth Fleeter"],
  ["酷酷的第五期团员", "Cool Fifth Fleeter"],
  ["酷酷的第五期团员／孤高的鱼类调查员", "Cool Fifth Fleeter / Piscine Researcher"],
  ["热心助人的第五期团员", "Helpful Fifth Fleeter"],
  ["我行我素的第五期团员", "Free-Spirited Fifth Fleeter"],
  ["勇于尝鲜的第五期团员", "Adventurous Fifth Fleeter"],
  ["有活力的第五期团员", "Energetic Fifth Fleeter"],
]);

function normalizeEnglishGameText(text) {
  // MHW 官方英文数据中部分 α/β/γ 与 Layered 之间缺少空格（如 "Uragaan αLayered Head"），补齐空格提升可读性
  return text.replace(/([αβγ]\+?)Layered\b/gu, "$1 Layered").trim();
}

function generatedEnglishName(name) {
  const hairstyleMatch = /^发型 (.+)$/u.exec(name);
  if (hairstyleMatch) {
    return `Hairstyle ${hairstyleMatch[1]}`;
  }
  const voiceMatch = /^(女性|男性)语音 (\d+) 号$/u.exec(name);
  if (voiceMatch) {
    const gender = voiceMatch[1] === "女性" ? "Female" : "Male";
    return `${gender} Voice ${voiceMatch[2]}`;
  }
  return manualNames.get(name);
}

await ensureAllAssetsCached();

const sourceMaps = {
  weapon: mergeMaps(ASSET_PAIRS.filter((p) => p.startsWith("WeaponData/"))),
  armor: mergeMaps(["ArmorData/chS_armorData.json"]),
  palicoArmor: mergeMaps(["OtomoData/chS_otomo_armorData.json"]),
  palicoWeapon: mergeMaps(["OtomoData/chS_otomo_weaponData.json"]),
  kinsect: mergeMaps(["InsectData/chS_insectData.json"]),
  pendant: mergeMaps(["PendantData/chS_pendantData.json"]),
  monster: mergeMaps(["MonsterData/chS_monsterData.json"]),
};

const globalSourceMap = mergeMaps(ASSET_PAIRS);
const modelIndex = JSON.parse(fs.readFileSync(modelIndexPath, "utf8"));
const names = new Map();
const missing = new Set();

function collect(entries, sourceMap) {
  for (const entry of entries ?? []) {
    for (const name of entry.displayNames ?? []) {
      const translated =
        generatedEnglishName(name) ?? sourceMap?.get(name) ?? globalSourceMap.get(name);
      if (translated) {
        names.set(name, normalizeEnglishGameText(translated));
      } else {
        missing.add(name);
      }
    }
  }
}

collect(modelIndex.weaponModels, sourceMaps.weapon);
collect(modelIndex.weaponRemapTargets, sourceMaps.weapon);
collect(modelIndex.armorModels, sourceMaps.armor);
collect(modelIndex.armorRemapTargets, sourceMaps.armor);
collect(modelIndex.hairModels, globalSourceMap);
for (const kind of Object.keys(sourceMaps)) {
  collect(
    modelIndex.assetModels?.filter((entry) => entry.modelKind === kind),
    sourceMaps[kind],
  );
}
for (const kind of new Set(modelIndex.assetModels?.map((entry) => entry.modelKind))) {
  if (!sourceMaps[kind]) {
    collect(modelIndex.assetModels?.filter((entry) => entry.modelKind === kind), globalSourceMap);
  }
}
collect(modelIndex.palicoArmorRemapTargets, sourceMaps.palicoArmor);
collect(modelIndex.slingerRemapTargets);
collect(modelIndex.voiceModels);

const output = {
  schemaVersion: 1,
  gameVersion: modelIndex.gameVersion,
  locale: "en",
  source: {
    title: "Synthlight/MHW-Editor paired chS/eng game text",
    url: `https://github.com/${REPO_OWNER}/${REPO_NAME}`,
    commit: COMMIT_SHA,
    method: "按同一官方游戏文本键将 chS 与 eng 精确配对",
  },
  names: Object.fromEntries([...names].sort(([left], [right]) => left.localeCompare(right, "zh-Hans-CN"))),
  fallbackNames: [...missing].sort((left, right) => left.localeCompare(right, "zh-Hans-CN")),
};

fs.writeFileSync(outputPath, `${JSON.stringify(output, null, 2)}\n`, "utf8");
console.log(`已生成 ${names.size} 条官方英文名称，${missing.size} 条保留回退。`);
if (missing.size > 0) {
  console.log("回退项示例（前 40 条）：");
  console.log([...missing].slice(0, 40).join("\n"));
}
