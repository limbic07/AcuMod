# 开发说明

本文档记录当前真实的开发命令、目录结构与前后端修改检查清单（Windows PowerShell 环境）。

## 常用开发命令

### 前端与桌面运行（仓库根目录）

```powershell
npm install
npm run typecheck    # 仅运行 vue-tsc --noEmit
npm run build        # vue-tsc --noEmit + vite build（修改前端后必跑）
npm run dev          # 单独启动 Vite（端口 1420）
npm run tauri:dev    # 启动 Tauri 桌面开发模式（须在本机正常桌面会话运行）
npm run tauri:build  # 打包正式桌面安装包
```

其他辅助脚本：
- `npm run data:armor-menu-order`：重新生成 `references/mhwi-data/curated/armor-menu-order.json`。
- `node scripts/build-mhwi-english-game-text.mjs`：重新生成 `references/mhwi-data/curated/game-text-en.json`。
- `node scripts/build-mhwi-traditional-game-text.mjs <MHW-Editor-Assets目录>`：重新生成 `references/mhwi-data/curated/game-text-zh-hant.json`。
- `npm run preview`：预览 `dist/` 构建产物。

### Rust 后端（`src-tauri/`）

```powershell
Set-Location src-tauri
cargo fmt
cargo check
cargo test --lib                  # 运行全部单元测试
cargo test --lib studio_          # 定向运行实机预览模块单测
```

> 说明：`src-tauri/src/lib.rs` 已在 `#[cfg(test)]` 下通过 `.drectve` 节自动嵌入 Common-Controls v6 清单，确保 Windows MSVC 下 `cargo test --lib` 不会触发 `0xc0000139`。

### MHW 实机预览原生插件（`mhw-studio-plugin/`）

```powershell
Set-Location mhw-studio-plugin
cargo fmt
cargo test
cargo build --release
# 将产物同步到 Acumod 打包资源目录：
Copy-Item -Force .\target\release\acumod_studio.dll ..\src-tauri\resources\plugins\acumod_studio.dll
```

> 仅修改 Markdown 文档时，不需要运行前端或 Rust 构建命令。

## 现行目录结构

```text
src/
  App.vue                         应用主协调层与工作区视图
  api/                            前端类型化 Tauri invoke 封装（app/game/modLibrary/operations/agent/studioPreview）
  components/                     可复用 UI 组件与独立功能面板
  domain/                         前端纯域逻辑（排序、分组建议、游戏文本本地化、防具菜单顺序、防具标签）
  i18n/                           零外部依赖响应式双语框架与后端文案本地化映射
  styles/                         主题样式（claude-light-theme.css）

src-tauri/
  tauri.conf.json                 Tauri 2 窗口、严格 CSP 与打包资源配置
  capabilities/default.json       最小权限声明
  resources/
    unpackers/7zip/               随包 7-Zip 解包组件
    plugins/acumod_studio.dll     随包实机预览原生插件
  src/
    lib.rs                        Tauri 初始化、状态管理、关窗保护与 invoke_handler 注册
    operations.rs                 OperationCoordinator 串行锁与进度上报
    commands/                     薄 Tauri command（app/game/mod_library/agent/studio_preview）
    services/                     业务服务（game/mod_import_session/mod_library/model_recognition/model_remap/legacy_box/mod_state_sync/studio_preview/studio_capture/agent/*）
    storage/config.rs             AppData/config.json 原子读写

mhw-studio-plugin/                纯 Rust 零外部依赖 cdylib（输出 acumod_studio.dll）
references/
  mhwi-data/curated/              内置模型索引、防具菜单顺序与繁中/英文游戏文本对照表
  knowledge/sources/              AcuAI 内置只读帮助与 MHW MOD 基础规则 JSON
scripts/                          游戏索引与多语言游戏文本生成脚本
```

## Tauri invoke 检查清单

新增或修改前后端命令时，必须逐项同步核对：

1. 前端 `src/api/*.ts` 的 `invoke()` 命令名与参数名（Tauri 默认将 Rust `snake_case` 参数映射为前端 `camelCase`）。
2. 前端 TypeScript DTO 接口与 Rust `#[serde(rename_all = "camelCase")]` 字段完全匹配。
3. Rust `#[tauri::command]` 函数签名、返回 `Result<T, String>` 及 `Serialize`/`Deserialize` 派生。
4. `src-tauri/src/lib.rs` 中 `tauri::generate_handler![...]` 已注册该命令。

## 后台任务与快照检查清单

涉及目录扫描、解包、复制、删除或修改 MOD 状态时：

1. 命令使用 `async fn`，通过 `operations::run_blocking_operation` 串行执行，避免阻塞主线程或并发写坏 manifest。
2. 已知文件总数时通过 `OperationReporter` 上报真实进度，结束后向 `AcumodData/logs/operation-timings.log` 追加耗时（禁止记录密钥或文件内容）。
3. 任何改变 manifest、分类、分支组、预设、冲突顺序或浏览顺序的操作都须同步维护 `workspace-snapshot.json`，避免用无谓全量重扫代替增量更新。
