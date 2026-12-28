<div align="center">
  <img src="src-tauri/icons/128x128.png" alt="Acumod Logo" width="88" height="88" />
  <h1>Acumen MOD Manager (Acumod)</h1>
  <p>面向《怪物猎人：世界 Iceborne》的现代桌面 MOD 管理器</p>
  <p>
    <strong>简体中文</strong> · <a href="README.en.md">English</a>
  </p>
  <p>
    <a href="https://github.com/limbic07/AcuMod/releases"><img src="https://img.shields.io/github/v/release/limbic07/AcuMod?display_name=tag&style=flat-square" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-0078D6?style=flat-square&logo=windows" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    <img src="https://img.shields.io/badge/Vue-3-4FC08D?style=flat-square&logo=vuedotjs&logoColor=white" alt="Vue 3" />
    <img src="https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust" alt="Rust" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-green?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

---

**Acumen MOD Manager（Acumod）** 是一款基于 **Tauri 2 + Vue 3 + Rust** 构建的《怪物猎人：世界 Iceborne》（MHW:IB）桌面 MOD 管理器。

它采用**本地只读备份 + 复制式部署 + 记录驱动清理**的稳健方案管理游戏目录，内置统一 MOD 导入引擎、全局冲突优先级管理、模型识别与热改绑、实机外观自动拍封面插件，以及完全可选的 AcuAI 助手。

## 核心功能

### 统一 MOD 导入引擎
- **多格式与拖放导入**：直接拖入文件夹或 `.zip` / `.7z` / `.rar` 压缩包（内置 7-Zip，无需额外安装），自动支持多选及多层嵌套压缩包。
- **透明确认弹窗**：自动识别标准 `nativePC`、Stracker's Loader、SharpPluginLoader (SPL) 与 AsteraLoader 目录结构；对目录外额外文件与附带说明文件提供清晰分类与勾选，**绝不静默丢弃未知文件**。
- **导入前编辑**：在确认弹窗中即可修改 MOD 显示名称、选择或新建分类标签，并将多选变体直接合并为分支组或独立 MOD 导入。
- **狩技 MOD 盒子迁移**：支持对旧「狩技 MOD 盒子」目录进行**只读扫描与批量迁移**，并通过内容比对自动同步游戏目录中的实际启用状态，不改动游戏文件。

### MOD 库与日常管理
- **列表 / 图标双视图**：支持高密度信息表格与高清封面图标网格一键切换；图标模式支持可视区高清立绘懒加载与「带预览优先」排序。
- **安全启停与一键还原**：单项/批量启用、禁用、卸载与「还原纯净游戏」；遇到未由 Acumod 记录的游戏目录文件时，强制弹窗汇总并需用户确认后才覆盖。
- **分支组与自动分组**：将同一外观的不同版本/色款归入分支组折叠管理，支持自动检测高度冲突的相似 MOD 一键建议成组。
- **预设与两级分类**：随时保存当前启用组合为 MOD 预设（可选联动保存模型改绑配置），一键切换整套配置；支持两级多分类、实时搜索与多维筛选排序。

### 全局冲突优先级管理
- **全局排序视图**：统一列出所有存在文件冲突的已启用 MOD，支持**鼠标拖拽排序**、上下移与一键置顶（列表越靠上，最终覆盖优先级越高）。
- **精确冲突透视**：清晰展示每个冲突文件路径及其当前生效胜出者；应用新优先级时采用增量覆写，仅更新胜出者发生变化的文件。

### 模型识别与启用态热改绑
- **全量内置索引**：内置 MHW:IB `15.10.00` 模型索引，自动识别武器、防具/外观装备、发型、随从装备、猎虫、挂件、NPC、投射器/飞翔爪、人物语音、武器语音、特效范围与插件。
- **安全模型改绑**：支持武器、防具、随从防具、投射器/飞翔爪与发型的模型替换目标改绑，自动按游戏外观菜单顺序分组并可过滤空闲槽位，同步安全重写 `.mrl3` 贴图路径与 `.evam` 飞翔爪绑定。
- **启用态热改绑**：无需手动先禁用，已启用的 MOD 修改目标保存后将自动清理旧槽位、应用新改绑并重新部署生效。

### 实机外观预览与自动拍封面（基于 Stracker's Loader）
- **独立「外观预览」画廊**：集中展示防具外观实机立绘大图，点击即可放大浏览并快捷启停对应 MOD。
- **游戏内原生自动棚拍**：通过纯 Rust 零依赖原生插件 `acumod_studio.dll`（`mhw-studio-plugin/`），在 MHW「选择保存资料」界面仅于内存中切换运行时渲染外观并自动抓图裁剪封面，支持**单套拍摄**与**全自动批量补拍队列**（含正面站姿锁定、选档界面防误拍校验、异常自动回滚）。
- **零存档风险**：仅改内存渲染值，**绝不读取或修改 `SAVEDATA1000` 存档文件**，拍完立即恢复角色原外观。

### 完整双语界面 & 多语言官方游戏文本
- **界面双语**：设置页支持 `简体中文` / `English` 即时切换（含 AcuAI 对话语言联动）。
- **官方多语言游戏文本**：武器、防具、外观装备、怪物等游戏内名称支持在 `简体中文` / `繁體中文` / `English` 间独立切换（内置官方配对英文与繁中名称表，并支持跨语言检索）。

### 轻量 AcuAI 助手（完全可选）
- 传统 MOD 管理器 **100% 独立可用**，不依赖任何 AI 或联网服务。
- 如需辅助管理，可在设置中配置 DeepSeek V4（API Key 仅保存在 Windows 凭据管理器），通过自然语言查询本地 MOD/冲突/改绑选项、联网检索 MOD 页面，或生成需**用户点击确认后才执行**的受控操作计划。

---

## 下载与使用

1. 前往 [Releases](https://github.com/limbic07/AcuMod/releases) 下载适用于 Windows x64 的最新安装包（如 `Acumod_x.x.x_x64-setup.exe`）。
2. 启动后在 **设置 → 游戏目录** 中点击「自动检测」或手动选择 `Monster Hunter World` 根目录。
3. 将任意 MOD 文件夹或 `.zip` / `.7z` / `.rar` 压缩包拖入窗口，或点击左上角「导入 MOD」即可开始使用。

> **关于 Windows SmartScreen**：当前发布版未购置商业代码签名证书，首次安装运行可能出现未知发布者提示，核对来源为本仓库 Releases 后选择「仍要运行」即可。
>
> **关于实机外观预览**：仅在你需要使用自动拍摄实机封面功能时，才需预先安装 [Stracker's Loader](https://www.nexusmods.com/monsterhunterworld/mods/1982)。然后在「外观预览」页点击安装插件，启动 MHW 并停留在「选择保存资料」（右侧显示角色模型）的选档界面即可一键补拍。

## 安全与数据边界

- **原始副本只读**：导入后的 MOD 存放在 `AcumodData/mods/installed/<mod_id>/content/`，改绑与部署永不改写原始副本。
- **记录驱动清理**：禁用、卸载与「还原纯净游戏」严格依据 `manifest.json` 记录的 `deployedFiles` 删除文件，不会盲目删除游戏本体或未追踪文件。
- **便携优先存储**：运行数据 `AcumodData/` 优先保存在程序同级目录（无写权限时自动回退至 `%LOCALAPPDATA%\Acumod\AcumodData`）；小配置存于系统 `AppData/config.json`。
- **凭据安全**：AcuAI API Key 仅通过 Rust 写入 Windows 凭据管理器，不落盘明文 JSON、不回传前端、不写入日志。

---

## 从源码构建

### 环境要求
- Windows 10 / 11 (x64)
- [Node.js](https://nodejs.org/) 20+ 与 npm
- [Rust](https://rustup.rs/)（已通过 `rust-toolchain.toml` 固定工具链）与 MSVC Build Tools
- Tauri 2 Windows 构建依赖（WebView2，Windows 10/11 通常已预装）

### 常用命令

```powershell
# 安装前端依赖
npm install

# 启动 Tauri 桌面开发模式
npm run tauri:dev

# 前端类型检查与生产构建
npm run build

# 打包正式安装包
npm run tauri:build
```

Rust 后端校验与单测：

```powershell
Set-Location src-tauri
cargo fmt --check
cargo check
cargo test --lib
```

单独编译实机预览原生插件（可选，仓库 `src-tauri/resources/plugins/acumod_studio.dll` 已内置预编译产物）：

```powershell
Set-Location mhw-studio-plugin
cargo build --release
Copy-Item -Force .\target\release\acumod_studio.dll ..\src-tauri\resources\plugins\acumod_studio.dll
```

更多架构设计、目录结构与安全边界细节，请查阅 [项目文档 (docs/README.md)](docs/README.md)。

---

## 数据来源与致谢

- **[7-Zip](https://www.7-zip.org/)**：随包提供用于解压 `.zip` / `.7z` / `.rar` 的命令行组件（遵循 GNU LGPL + unRAR restriction，详见 [`src-tauri/resources/unpackers/7zip/License.txt`](src-tauri/resources/unpackers/7zip/License.txt)）。
- **[Synthlight/MHW-Editor](https://github.com/Synthlight/MHW-Editor)**：提供用于构建官方简/繁/英游戏名称对照表的成对文本来源。
- **[MHW Voice Changer](https://github.com/NathanCruz98/MHWVoiceChanger)**（MIT）：提供角色创建语音序号映射参考。
- **MHW Modding 社区 & Stracker's Loader**：提供模型路径规范与原生插件加载生态支持。

## 许可协议与免责声明

- 本项目源代码基于 [MIT License](LICENSE) 开源。随包分发的第三方二进制组件及游戏文本衍生映射数据分别沿用其原有许可或权利归属。
- 本项目为非官方粉丝开源工具，与 Capcom Co., Ltd. 无任何隶属或官方合作关系。《Monster Hunter: World》及其相关商标、游戏名称与资产版权均归 Capcom Co., Ltd. 所有。
