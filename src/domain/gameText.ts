import traditionalGameText from "../../references/mhwi-data/curated/game-text-zh-hant.json";
import englishGameText from "../../references/mhwi-data/curated/game-text-en.json";

export type GameTextLanguage = "simplifiedChinese" | "traditionalChinese" | "english";

const traditionalNames = traditionalGameText.names as Record<string, string>;
const englishNames = englishGameText.names as Record<string, string>;

const englishFallbackTerms: Record<string, string> = {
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
  头部: "Head",
  身体: "Chest",
  腕部: "Arms",
  腰部: "Waist",
  脚部: "Legs",
  武器: "Weapon",
  防具: "Armor",
  发型: "Hairstyle",
  脸型: "Face",
  语音: "Voice",
  怪物: "Monster",
  随从防具: "Palico Armor",
  随从武器: "Palico Weapon",
  猎虫: "Kinsect",
  饰品: "Pendant",
  家具: "Room Decor",
  噗吱猪: "Poogie",
  投射器: "Slinger",
  插件: "Plugin",
  加载器: "Loader",
  "AsteraLoader 加载器": "AsteraLoader",
  "AsteraLoader 插件": "AsteraLoader Plugin",
  "SPL (C#) 插件": "SPL (C#) Plugin",
  "Stracker's Loader": "Stracker's Loader",
  "通用投射器/飞翔爪": "Universal Slinger / Clutch Claw",
  武器音效: "Weapon Voice / SFX",
  人物语音: "Character Voice",
};

/** 切换武器、防具、怪物、发型等 MHW 游戏内容名称；未命中官方表时按规则兜底。 */
export function localizeGameText(value: string, language: GameTextLanguage): string {
  if (language === "traditionalChinese") {
    return traditionalNames[value] ?? value;
  }
  if (language === "english") {
    const direct = englishNames[value] ?? englishFallbackTerms[value];
    if (direct) return direct;
    const hairMatch = /^发型\s+(.+)$/u.exec(value);
    if (hairMatch) return `Hairstyle ${hairMatch[1]}`;
    const voiceMatch = /^(女性|男性)语音\s+(\d+)\s*号$/u.exec(value);
    if (voiceMatch) {
      return `${voiceMatch[1] === "女性" ? "Female" : "Male"} Voice ${voiceMatch[2]}`;
    }
    const weaponVoiceMatch = /^(.+?)语音$/u.exec(value);
    if (weaponVoiceMatch && englishFallbackTerms[weaponVoiceMatch[1]]) {
      return `${englishFallbackTerms[weaponVoiceMatch[1]]} Voice`;
    }
    return value;
  }
  return value;
}

export function localizeGameTexts(values: string[], language: GameTextLanguage): string[] {
  return values.map((value) => localizeGameText(value, language));
}
