# Acumod 文档入口

本目录记录 Acumen MOD Manager（简称 Acumod）的当前架构、功能边界、开发方式与安全约束。文档遵循「少而清楚、只写现行事实」原则；代码与文档冲突时以代码为准并同步修正文档。

## 当前项目定位与状态

Acumod 是一款支持**简体中文 / English 双语界面**的《怪物猎人：世界 Iceborne》（MHW:IB）桌面 MOD 管理器，包含三大模块：

1. **传统 MOD 管理器（主干，完全独立可用）**
   - 游戏目录自动检测与校验、Steam 一键启动、界面中英切换，以及**简中 / 繁中 / 英文**官方游戏文本独立切换。
   - 统一 MOD 导入引擎与全局确认弹窗：支持文件夹与 `.zip`/`.7z`/`.rar`（内置 7-Zip，支持多层嵌套压缩包、SPL / AsteraLoader 识别、零静默丢弃、导入前改名与打标签）、窗口拖放导入，以及狩技 MOD 盒子只读迁移与游戏状态自动同步。
   - 列表 / 图标双视图、复制式启停、卸载、一键还原纯净游戏、全局冲突优先级拖拽排序与覆盖确认、两级多分类、手动/多维排序、分支组管理与自动分组建议、MOD 预设管理。
   - 基于内置 `15.10.00` 索引（`references/mhwi-data/curated/model-index.json`）的模型替换识别与安全热改绑（武器、防具、随从防具、投射器/飞翔爪、发型；支持启用态直接改绑并自动重部署，同步重写 `.mrl3` 贴图路径与 `.evam` 绑定）。
2. **实机外观预览与自动拍封面（基于 Stracker's Loader）**
   - 独立「外观预览」画廊页 + 纯 Rust 零依赖原生插件 `mhw-studio-plugin`（产物 `acumod_studio.dll`）。
   - 仅在 MHW「选择保存资料」选档界面通过内存热换装自动拍摄高清立绘封面（含正面站姿锁定、选档界面防误拍校验、单套与全自动批量队列、异常回滚），**绝不修改 `SAVEDATA1000` 存档文件**。
3. **轻量 AcuAI 助手（完全可选）**
   - 直连 DeepSeek V4（`deepseek-v4-flash` / `deepseek-v4-pro`），全链路流式输出、实时 Markdown 渲染并自动跟随界面语言（中/英）回复。
   - 固定 10 个核心工具：本地 MOD/冲突/改绑查询、受用户确认的操作计划（批量启停/卸载、冲突优先级、模型改绑）、联网搜索 MOD 页面、内置精简说明检索（`builtin_docs.rs`）。

## 已确认技术事实

| 项目 | 现行配置 |
| --- | --- |
| 应用名 / 包名 / 版本 | `Acumod`（Acumen MOD Manager）/ `acumod` / `0.1.0` |
| 桌面框架与端口 | Tauri 2（`com.acumod.app`），Vite 开发端口 `1420` |
| 前端技术栈 | Vue 3 + TypeScript + Vite（npm），零额外依赖响应式 i18n（`src/i18n/index.ts`） |
| 后端技术栈 | Rust 2021 edition，`serde` / `serde_json` DTO，`tauri-plugin-dialog` / `tauri-plugin-opener` |
| 配置与数据存储 | `AppData/config.json` 存小配置；`AcumodData/` 优先放软件同级目录（不可写时回退 `%LOCALAPPDATA%\Acumod\AcumodData`） |
| 实机预览插件 | 独立零依赖 Rust `cdylib` crate `mhw-studio-plugin/`，随应用打包至 `src-tauri/resources/plugins/acumod_studio.dll` |

## 现行文档阅读顺序

按当前任务按需阅读，不必通读全部：

1. [`docs/README.md`](README.md)：当前真实状态快照与入口（本文）。
2. [`docs/architecture.md`](architecture.md)：前后端分层、数据流、存储、AcuAI 与实机预览架构。
3. [`docs/ui-design.md`](ui-design.md)：工作区布局、组件职责与视觉交互规范。
4. [`docs/features.md`](features.md)：已实现核心功能清单与后续规划。
5. [`docs/development.md`](development.md)：常用命令、真实脚本、目录约定与检查清单。
6. [`docs/security.md`](security.md)：路径安全、部署与改绑校验、AcuAI 与原生插件安全边界。
