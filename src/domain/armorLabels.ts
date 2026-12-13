type GameTextLocalizer = (value: string) => string;

const armorPartSuffix =
  /[·・‧](?:头部|身体|腕部|腰部|脚部|頭部|身體|腕部|腰部|腳部)$/u;
const englishArmorPartSuffix = /\s+(?:Head|Chest|Arms|Torso|Waist|Legs)$/i;

/**
 * 套装目标可能是五部位名称，也可能是头套、耳饰等单件外观。
 * 先提取共同套装名（兼容中/繁/英命名规则），再接受完整“服装/Layered”名称，最后回退到原始名称。
 */
export function armorTargetDisplayLabel(
  displayNames: readonly string[],
  modelId: string,
  localize: GameTextLocalizer,
): string {
  const localizedNames = displayNames
    .map((name) => localize(name).trim())
    .filter((name) => name && !name.toLocaleLowerCase().includes("dummy"));

  for (const name of localizedNames) {
    const zhSetName = name.replace(armorPartSuffix, "");
    if (zhSetName !== name && zhSetName) {
      return zhSetName;
    }
    const enSetName = name.replace(englishArmorPartSuffix, "");
    if (enSetName !== name && enSetName) {
      return enSetName;
    }
  }

  const standaloneOutfit = localizedNames.find((name) => /服装|服裝|\bLayered\b/iu.test(name));
  return standaloneOutfit ?? localizedNames[0] ?? modelId;
}
