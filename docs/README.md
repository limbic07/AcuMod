# Acumod 文档入口

本目录记录 Acumen MOD Manager（简称 Acumod）的当前架构、功能边界、开发方式与安全约束。文档遵循「少而清楚、只写现行事实」原则；代码与文档冲突时以代码为准并同步修正文档。

## 当前项目定位与状态

Acumod 是面向简体中文用户的《怪物猎人：世界》（MHW）桌面 MOD 管理器，包含三大模块：

1. **传统 MOD 管理器（主干，独立可用）**
   - 游戏目录自动检测与校验、Steam 启动、简繁游戏文本切换。
   - 文件夹与 `.zip`/`.7z`/`.rar` 导入（内置 7-Zip，支持两层内嵌压缩包与多候选分支）、拖放导入、狩技 MOD 盒子只读导入与自动状态同步。
   - 复制式启停、卸载、一键还原纯净游戏、冲突组排序与覆盖确认、两级多分类、手动/自动排序、分支组管理、MOD 预设管理。
   - 基于内置 `15.10.00` 索引（`references/mhwi-data/curated/model-index.json`）的模型替换识别与安全改绑（武器、防具、随从防具、投射器/飞翔爪、发型；同步重写 MRL3 贴图路径与 EVAM 绑定）。
2. **轻量 AcuAI 助手（完全可选）**
   - 直连 DeepSeek V4（`deepseek-v4-flash` / `deepseek-v4-pro`），全链路流式输出与实时 Markdown 渲染。
   - 固定 10 个核心工具：本地 MOD/冲突/改绑查询、受确认操作计划（批量启停/卸载、冲突优先级、模型改绑）、联网搜索 MOD 页面、内置精简说明检索（`builtin_docs.rs`）。
   - 已移除外部 `.acukb`/`.acumhwdb` 知识包体系、`rusqlite` 依赖、浏览器下载轮询线程与重型二进制分析模块（历史文档见 `docs/archive/`）。
3. **实机预览引擎（开发分支 `feat/in-game-auto-preview`）**
   - 通过 Stracker's Loader 加载纯 Rust 原生插件 `mhw-studio-plugin`（产物 `acumod_studio.dll`），在 MHW 选档界面或据点直接切换内存渲染外观并自动抓图，绝不修改 `SAVEDATA1000`。

## 已确认技术事实

| 项目 | 现行配置 |
| --- | --- |
| 应用名 / 包名 / 版本 | `Acumod`（Acumen MOD Manager）/ `acumod` / `0.1.0` |
| 桌面框架与端口 | Tauri 2（`com.acumod.app`），Vite 开发端口 `1420` |
| 前端技术栈 | Vue 3 + TypeScript + Vite（npm） |
| 后端技术栈 | Rust 2021 edition，`serde` / `serde_json` DTO，`tauri-plugin-dialog` / `tauri-plugin-opener` |
| 配置与数据存储 | `AppData/config.json` 存小配置；`AcumodData/` 优先放软件同级目录（不可写时回退 `%LOCALAPPDATA%\Acumod\AcumodData`） |
| 实机预览插件 | 独立零依赖 Rust `cdylib` crate `mhw-studio-plugin/`，随应用打包至 `src-tauri/resources/plugins/acumod_studio.dll` |

## 现行文档阅读顺序

按当前任务按需阅读，不必通读全部：

1. `docs/README.md`：当前真实状态快照与入口（本文）。
2. `docs/architecture.md`：前后端分层、数据流、存储、AcuAI 与实机预览架构。
3. `docs/ui-design.md`：工作区布局、组件职责与视觉交互规范。
4. `docs/features.md`：已实现功能清单与实机预览切片路线。
5. `docs/development.md`：常用命令、真实脚本、目录约定与检查清单。
6. `docs/security.md`：路径安全、部署与改绑校验、AcuAI 与原生插件安全边界。
