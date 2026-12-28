# 架构设计

核心原则：**先保证传统 MOD 管理器可靠、独立，再将实机预览与 AcuAI 接入同一套受控 Rust 边界**。UI、Tauri command、Rust service 与磁盘/内存操作保持清晰分层。

## 分层与端到端链路

```text
Vue UI (src/App.vue + src/components/*)
  -> 类型化 IPC 封装 (src/api/*)
  -> 薄 Tauri Command (src-tauri/src/commands/*)
  -> 后台任务协调器 (src-tauri/src/operations.rs，重任务串行 + 进度事件)
  -> Rust 业务 Service (src-tauri/src/services/*)
  -> 结构化 DTO (serde JSON) 返回前端
```

- **前端（`src/`）**：只负责界面状态、展示 DTO、双语本地化（`src/i18n/index.ts`）、确认弹窗和调用 `src/api/*`；不直接读写游戏目录或自行拼接部署路径。
- **Tauri Command（`src-tauri/src/commands/`）**：只做参数接收、调度后台任务、调用 service 和错误转换，不堆砌业务逻辑。
- **Rust Service（`src-tauri/src/services/`）**：承载路径校验、统一会话导入、复制式部署、全局冲突协调、模型识别/热改绑、狩技盒子迁移、实机预览控制与 AcuAI 编排。
- **配置存储（`src-tauri/src/storage/config.rs`）**：读写 `AppData/config.json`（游戏根目录、界面语言 `uiLanguage`、游戏文本语言 `gameTextLanguage`、DeepSeek 模型）。

## 数据与存储布局

```text
AppData/
  config.json                       小配置（游戏目录、界面语言、游戏文本语言、DeepSeek 模型）

AcumodData/                         便携优先（exe 同级），不可写时回退 %LOCALAPPDATA%\Acumod\AcumodData
  logs/operation-timings.log        后台任务类型、结果与耗时（不含凭据或文件内容）
  cache/preview_thumbs/             实机拍摄防具立绘封面（缩略图 + 高清原图 + 索引）
  mods/
    installed/<mod_id>/
      manifest.json                 单一事实来源：文件清单、启用状态、deployedFiles、改绑选择、分类、排除项
      content/                      原始只读 MOD 副本（永不改写）
    installed/conflict-orders.json  全局冲突优先级（越靠上最终覆盖优先级越高）
    mod-library-order.json          MOD 库手动浏览顺序与原始导入基准顺序（不参与部署）
    branch-groups.json              分支组元数据（仅组名与成员 ID，不改变独立部署）
    presets.json                    用户保存的启用组合预设（可选包含改绑状态）
    workspace-snapshot.json         可丢弃可重建的读取缓存（加速启动与局部刷新）
    staging/imports/                压缩包解包与导入会话临时目录（用完即清）
```

> Acumod 只维护一套当前实际部署状态；旧版本遗留的 `profiles.json` 不读取、不写入、不自动删除。

## 核心子系统

### 1. 统一导入引擎（`services/mod_import_session.rs`）

- **两阶段会话**：`analyze_import_sources` 负责解包压缩包/扫描目录、检测嵌套包、识别 `nativePC` / Stracker's Loader / SPL / AsteraLoader 与额外文件，并返回结构化 `ImportSessionPlan`；用户在 `ImportModModal.vue` 中编辑名称、标签、分支组合并策略与文件勾选后，再由 `execute_import_session` 统一落盘并清理暂存目录。

### 2. 复制式部署与全局冲突协调（`services/mod_library.rs`）

- **安装**：复制到 `AcumodData/mods/installed/<mod_id>/content/`，不写入游戏目录。
- **启用**：按有效部署计划（含模型改绑和部署排除过滤）复制到游戏目录，并记录 `deployedFiles`。
- **禁用 / 卸载 / 一键还原**：严格只删除 `manifest.json` 记录过的 `deployedFiles` 并清理空目录；禁用/卸载后自动重协调同冲突路径的下一个已启用 MOD。
- **全局冲突优先级**：`ConflictManagerView.vue` 基于精确冲突文件清单展示所有冲突 MOD 的全局顺序，提交时先预检变更文件数，再增量覆写胜出者变化的文件。
- **后台任务串行（`operations.rs`）**：`OperationCoordinator` 保证同一时间只运行一个写任务，通过 `acumod://operation-progress` 推送阶段与文件级进度，并阻止任务执行中强行关窗。

### 3. 模型识别与安全热改绑（`services/model_recognition.rs`、`services/model_remap.rs`）

- 内置 `references/mhwi-data/curated/model-index.json`、`armor-menu-order.json` 与简/繁/英游戏文本对照表，识别武器、防具、发型、随从装备、猎虫、挂件、NPC、投射器/飞翔爪、人物语音、插件与武器语音。
- 支持武器、防具、随从防具、投射器和发型改绑；原始 `content/` 永不改写，仅在部署时按统一有效路径计划生成目标路径、重写 `.mrl3` 贴图路径与 `.evam` 飞翔爪绑定；已启用 MOD 保存改绑时自动先清理旧槽位再重新部署新槽位。

### 4. 狩技 MOD 盒子导入与状态同步（`services/legacy_box.rs`、`services/mod_state_sync.rs`）

- 只读扫描盒子 `config.ini` 与 `Mods_582010/<id>/info.xml`、`files/`，批量导入并按内容关联去重。
- 状态同步逐文件比对游戏目录内容，仅更新 Acumod 元数据（标为「观察所得」部署记录），不修改游戏目录。

### 5. 实机预览引擎（`mhw-studio-plugin/` + `services/studio_preview.rs` + `services/studio_capture.rs`）

```text
AppearanceGalleryView.vue / ModLibraryTable.vue / StudioCoverLightbox.vue
  -> src/api/studioPreview.ts
  -> commands/studio_preview.rs -> services/studio_preview.rs + services/studio_capture.rs
  -> 一键安装 resources/plugins/acumod_studio.dll 到 <game_dir>/nativePC/plugins/
  -> 空闲 5 部位 pl 槽位 NTFS 零复制暂存 + 原子写入 acumod_studio_cmd.json
  -> MHW 主线程（Stracker's Loader + sTicketManager 虚表低频轮询）
     -> 校验处于选档界面 -> 锁定正面待机站姿 -> 写内存 player + 0x13754 -> Refresh(player, 1, 0)
     -> 写出 acumod_studio_status.json 心跳
  -> Win32 PrintWindow(PW_RENDERFULLCONTENT) 抓图裁剪并缓存缩略图与高清图（异常自动清理回滚）
```

### 6. AcuAI 精简架构（`services/agent/`）

- 严格单向依赖：`services/agent` 调用传统查询/预览/执行 service；传统管理器不依赖也不等待 DeepSeek。
- 模块划分：`mod.rs`（内存会话与 turn 协调）、`deepseek.rs`（直连 `https://api.deepseek.com/chat/completions` SSE 流式与工具调用，并随 `ui_language` 注入中/英文回复指令）、`tools.rs`（固定 10 个白名单工具）、`builtin_docs.rs`（内置说明与 MHW MOD 规则）、`source_search.rs`（受白名单校验的 MOD 来源联网搜索）。
- 固定 10 工具：
  - 只读（7 个）：`search_local_mods`、`get_mod_details`、`get_enabled_conflicts`、`get_game_directory_status`、`get_mod_remap_options`、`search_builtin_docs`、`search_mod_sources`。
  - 写计划（3 个）：`create_mod_action_plan`、`create_conflict_order_plan`、`create_model_remap_plan`——仅生成 5 分钟有效内存计划（`planId`），用户确认后由 Rust 重新校验状态并走 `OperationCoordinator` 执行。
- 通过有序 `tauri::ipc::Channel<AgentEvent>` 向前端推流，API Key 存于 Windows Credential Manager（开发环境支持 `DEEPSEEK_API_KEY`）。
