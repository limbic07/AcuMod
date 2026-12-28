# UI 设计

Acumod 是面向高频管理 MOD 的跨语言（简体中文 / English）桌面工具。界面强调高信息密度、暖白克制层次与统一视觉风格；不做营销首页，不隐藏高风险操作的确认步骤。

## 信息架构

```text
无边框桌面壳 (WindowTitlebar)
  ├─ 左侧固定导航 (AppSidebar, 220px)
  │   ├─ 快捷入口：+ 导入 MOD（打开全局导入确认弹窗 ImportModModal）
  │   ├─ 工作区：MOD 库 | 冲突管理 | 外观预览 | AcuAI
  │   ├─ 工具：设置
  │   └─ 底部：已安装/已启用统计 + 一键开始游戏（Steam）
  ├─ 右侧主区
  │   ├─ 顶部栏 (AppTopbar：标题、预设切换、MOD 库筛选/排序、自动分组、刷新)
  │   ├─ 全局任务进度条 (OperationStatusBar：阶段、文件进度、耗时与提示)
  │   └─ 当前工作区页面 (library / conflicts / appearance / agent / settings)
  └─ 全局弹窗层 (ImportModModal / ModCardDetailModal / StudioCoverLightbox / 模型改绑 / 预设应用 / 确认弹窗)
```

切换侧边导航仅替换右侧当前页面，不中断后台任务或未完成状态；向窗口任意位置拖入压缩包或文件夹都会直接唤醒统一导入确认弹窗。

## 组件职责边界

- `WindowTitlebar.vue`：自定义标题栏、窗口拖拽与最小化/最大化/关闭。
- `AppSidebar.vue`：五视图切换（`library` / `conflicts` / `appearance` / `agent` / `settings`）、全局「导入 MOD」弹窗入口、冲突徽章、MOD 统计与启动游戏按钮。
- `AppTopbar.vue`：当前视图标题、刷新入口以及 MOD 库顶部动作插槽。
- `OperationStatusBar.vue`：订阅 `acumod://operation-progress`，展示当前后台任务进度与结果，不提供破坏一致性的中途取消。
- `ImportModModal.vue`：统一 MOD 导入确认弹窗，负责源选择、名称/分类编辑、多分支组合并选择与透明文件勾选。
- `ModLibraryToolbar.vue` / `ModLibraryTable.vue` / `ModCardDetailModal.vue` / `ModCategoryManager.vue` / `ModPresetPopover.vue` / `BranchGroupSuggestionDialog.vue`：MOD 库检索、排序、列表/图标双视图展示、卡片详情弹窗、分类、预设与自动分组弹窗；仅发出 UI 事件，不直接调用 Tauri。
- `ConflictManagerView.vue`：全局冲突优先级拖拽排序列表与精确冲突文件明细面板。
- `AppearanceGalleryView.vue` / `StudioCoverLightbox.vue`：独立外观预览画廊、实机预览插件安装/管理、一键补拍引导弹窗与高清封面灯箱。
- `FloatingAgentPanel.vue` / `AgentSettingsPanel.vue`：AcuAI 独立工作区对话面板与 DeepSeek 设置面板；只提交 `planId`，不持有文件操作逻辑。
- `App.vue`：跨页面状态协调与 `src/api/*` 调用中枢。

## 视觉与交互规范

- **统一亮色主题与尺寸**：`src/styles/claude-light-theme.css` 定义暖白画布、米灰侧栏、深色文字与克制陶土强调色（涵盖外观预览画廊、封面灯箱与各类弹窗，保持整体风格一致）；默认窗口 `1440 × 820`，最小 `1100 × 680`。使用系统字体栈，不在运行时远程拉取字体。
- **图标与弹窗**：统一使用本地线性 SVG 图标（`UiIcon.vue`），禁止使用 `window.confirm()` / `window.alert()` 等原生 WebView 弹窗；所有确认框使用应用内本地化弹窗，危险操作（卸载、一键还原、覆盖未纳管文件）使用危险色确认按钮。
- **MOD 库双视图**：
  - 列表模式固定列：「启用开关 | 复选框 | 序号（手动排序带拖拽把手） | 名称（含实机缩略图与行内编辑） | 分类（多选） | 替换信息（点击直接改绑） | 备注（行内编辑） | 行内操作按钮」。
  - 图标模式以高清实机立绘封面卡片为主（无封面时以图标与标题填充），卡片保留勾选与左下角快捷启停开关，支持「带预览优先」排序，点击卡片打开 `ModCardDetailModal`。
- **浏览与部署分离**：搜索、筛选、分类编辑、浏览排序与手动拖拽只影响展示，绝不改变 `conflict-orders.json` 覆盖优先级。
- **AcuAI 交互**：工具执行过程折叠为简短状态，不暴露原始 JSON/函数名；流式输出支持实时 Markdown 渲染（禁用原始 HTML 和远程图片，外部链接交由系统浏览器打开）；待确认计划卡片留在对话时间线原位。
- **多语言体验**：界面文案统一经 `src/i18n/index.ts`（`l(zh, en)` + 后端文案本地化）驱动；游戏物品与装备名称独立经 `src/domain/gameText.ts` 在简体中文、繁體中文与官方英文之间切换。
