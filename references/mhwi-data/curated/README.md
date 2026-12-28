# Curated MHWI Data

本目录保存由本地原始 MHWI 数据包生成、可直接供 Acumod 使用的精简索引。原始数据位于 `references/mhwi-data/raw/`，不会提交到 Git。

## model-index.json

`model-index.json` 由九张 `15.10.00` 数据表、三份 curated 社区映射和一份原版 EVAM 派生映射生成：

- `02_weapons.csv`：武器类型、武器 ID、游戏名称、主模型和附件模型路径。
- `03_armor.csv`：防具部位、防具 ID、幻化 ID、游戏名称和模型 ID。
- `09_palico_weapons.csv`、`10_palico_armor.csv`：随从武器和防具模型路径、ID 与中文名称。
- `12_pendants.csv`、`13_kinsects.csv`、`17_npc.csv`：挂件、猎虫和 NPC 模型 ID 与中文名称。
- `06_monsters.csv`、`18_poogie.csv`：怪物与噗吱猪服装的本地简体中文名称。
- `sources/hairstyles.json`：发型模型路径、角色创建界面槽位、Wiki 英文原名和官方简体中文名称，来源记录在文件内。
- `sources/extended-assets.json`：猎人手臂上的投射器/飞翔爪模型目录、关联防具资料，以及男女各 20 个角色创建语音序号与 `.nbnk` 文件名映射。
- `sources/additional-assets.json`：噗吱猪服装 ID 到 `pg` 资源目录的社区路径映射；名称仍来自本地中文表。
- `sources/armor-slinger-bindings.json`：从 Steam 版 `15.10.00` 原始 chunk 中的防具 EVAM 派生，按防具模型和性别记录实际飞翔爪 ID；不包含原始 EVAM 二进制文件。

生成命令：

```powershell
.\scripts\build-mhwi-model-index.ps1
```

原版 EVAM 已定向解包时，可重新生成派生映射：

```powershell
.\scripts\extract-mhwi-evam-bindings.ps1 -EvamRoot <extracted-evam-root>
```

脚本会过滤 `Unavailable`、`Invalid Message` 和 `dummy` 名称，按模型路径和类型合并共用同一模型的游戏内容。当前索引包含 906 条武器、1233 条防具、89 条发型、605 条扩展模型映射和 40 条人物语音映射，并通过 Rust `include_str!` 编译进应用。

主要字段：

- `weaponModels[].modelPath`：例如 `wp/swo/bs_swo001`。
- `weaponModels[].modelPart`：`main` 或 `accessory`。
- `weaponModels[].weaponType`、`weaponIds`、`displayNames`。
- `armorModels[].modelPath`：例如 `pl001_0000`。
- `armorModels[].armorPart`、`armorIds`、`layeredArmorIds`、`displayNames`。
- `hairModels[].modelPath`、`modelId`、`gameIds`、`displayNames`。
- `assetModels[]`：随从装备、猎虫、挂件、NPC、投射器/飞翔爪、怪物和噗吱猪服装的统一模型映射。
- `armorSlingerBindings[]`：原版防具 EVAM 的逐性别绑定；`slingerId: null` 表示原文件使用 `0xFFFFFFFF`，即没有飞翔爪。
- `voiceModels[]`：人物语音文件名、性别、角色创建序号和显示名称。

## armor-menu-order.json

`armor-menu-order.json` 由 `sources/armor-layered-menu-order-zh-hant.md` 的游戏内外观装备菜单录屏抄录生成。生成器先通过 `game-text-zh-hant.json` 的官方繁中名称关联 `model-index.json` 防具目标，再保存普通/进阶与大师位阶各自的菜单序号、统一全局序号和目标 ID。录屏名称与内置官方名称不一致的两项使用脚本内显式别名，不按数组位置猜测 ID；录屏未显示但本地表存在正式外观装备文本的“精英·妖水”“精英·龍 α／β”“精英·觸角 γ”按相邻幻化 ID 显式补入。无法对应菜单项的基础防具、`HARDUMMY` 和不可用模型保留在 `unorderedTargetIds` 供审计，但不进入用户改绑列表。

重新生成命令：

```powershell
npm run data:armor-menu-order
```

Rust 的防具改绑目标和 Vue 的 MOD 库分类排序共用这份生成数据，避免前后端维护两套顺序。

## game-text-zh-hant.json & game-text-en.json

`game-text-zh-hant.json` 与 `game-text-en.json` 分别保存模型索引会实际展示的官方繁體中文与英文游戏名称。数据从 [Synthlight/MHW-Editor](https://github.com/Synthlight/MHW-Editor) 固定提交 `a9fd86fd7dbd29fc3f85b1a2ea8ecb0f47458a94` 的成对 `chS_*.json` / `chT_*.json` / `eng_*.json` 游戏文本中，按同一个文本键精确配对生成，不进行字形猜测或机翻。武器、防具、随从装备、猎虫、挂件和怪物分别限定在对应文本表内匹配；发型编号、人物语音序号、噗吱猪服装、NPC 及 Acumod 自有标签使用单独维护的对照表。

重新生成命令：

```powershell
# 繁體中文
node .\scripts\build-mhwi-traditional-game-text.mjs <MHW-Editor-Assets目录>

# 英文（支持自动拉取并缓存至 src-tauri/target/analysis/MHW-Editor-source/Assets）
node .\scripts\build-mhwi-english-game-text.mjs
```

繁中生成器会排除一对多歧义键并记录 `fallbackNames`；英文映射当前覆盖全部 7,114 条模型显示名（0 条回退），并修正了少量外观装备英文文本中 `α/β/γ` 与 `Layered` 之间缺失空格的格式问题。上游仓库未见单独的数据许可文件，仅作为本地展示映射表登记来源与权利归属。

发型和旧式投射器路径来自社区维护的 Monster Hunter World Modding Wiki；飞翔爪显示名称资料仍保存在 `extended-assets.json`。防具与飞翔爪的运行时关系不再按同号猜测，而是使用原版 EVAM 派生表：当前包含 462 条绑定、234 个防具模型、14 条无飞翔爪记录和 5 个男女绑定不同的模型。防具改绑仅在 MOD 没有自带 EVAM、且确实包含原版配套 `slg` 时使用这张表推导目标路径；MOD EVAM 和用户显式选择始终优先。语音序号映射来自 MIT 许可的 [MHW Voice Changer](https://github.com/NathanCruz98/MHWVoiceChanger)。发布前仍需确认原始数据与 Wiki 衍生索引的再分发许可。
