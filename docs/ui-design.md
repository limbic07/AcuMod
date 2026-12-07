# UI 设计

Acumod 是面向高频管理 MOD 的简体中文桌面工具。界面强调高信息密度、克制层次和清晰操作反馈；不做营销首页，不隐藏高风险操作的确认步骤。

## 信息架构

```text
无边框桌面壳 (WindowTitlebar)
  ├─ 左侧固定导航 (AppSidebar, 220px)
  │   ├─ 快捷入口：导入 MOD
  │   ├─ 工作区：MOD 库 | 冲突管理 | AcuAI
  │   ├─ 工具：设置
  │   └─ 底部：已安装/已启用统计 + 一键开始游戏（Steam）
  ├─ 右侧主区
  │   ├─ 顶部栏 (AppTopbar：标题、预设切换、MOD 库筛选/排序、刷新)
  │   ├─ 全局任务进度条 (OperationStatusBar：阶段、文件进度、耗时与提示)
  │   └─ 当前工作区页面 (library / import / conflicts / agent / settings)
  └─ AcuAI 悬浮助手 (FloatingAgentPanel，可在非 agent 页随时展开)
```

切换侧边导航仅替换右侧当前页面，不中断或重置未完成的导入预览、后台任务或确认状态。

## 组件职责边界

- `WindowTitlebar.vue`：自定义标题栏、拖拽与最小化/最大化/关闭。
- `AppSidebar.vue`：五视图切换（`library` / `import` / `conflicts` / `agent` / `settings`）、冲突徽章、MOD 统计与启动游戏按钮。
- `AppTopbar.vue`：当前视图标题、刷新入口以及 MOD 库顶部动作插槽。
- `OperationStatusBar.vue`：订阅 `acumod://operation-progress`，展示当前后台任务进度与结果，不提供破坏一致性的中途取消。
- `ModLibraryToolbar.vue` / `ModLibraryTable.vue` / `ModCategoryManager.vue` / `ModPresetPopover.vue` / `BranchGroupSuggestionDialog.vue`：MOD 库检索、排序、表格展示、分类、预设与自动分组弹窗；仅发出 UI 事件，不直接调用 Tauri。
- `FloatingAgentPanel.vue` / `AgentSettingsPanel.vue`：AcuAI 对话面板（支持独立视图与悬浮窗口）与 DeepSeek 设置面板；只提交 `planId`，不持有文件操作逻辑。
- `StudioPreviewPanel.vue`：设置页内的实机预览引擎面板，负责插件状态检测（仅在设置页可见时 1.5s 轮询）、一键安装/更新/卸载、按 `pl` 编号联调换装与分步诊断。
- `App.vue`：当前跨页面状态协调与 `src/api/*` 调用中枢。

## 视觉与交互规范

- **主题与尺寸**：`src/styles/claude-light-theme.css` 定义暖白画布、米灰侧栏、深色文字与克制强调色；默认窗口 `1440 × 820`，最小 `1100 × 680`。使用系统 UI / 苹方 / 微软雅黑字体栈，不在运行时远程拉取字体。
- **图标与弹窗**：统一使用本地线性 SVG 图标（`UiIcon.vue`），禁止使用 `window.confirm()` / `window.alert()` 等原生 WebView 弹窗；所有确认框使用应用内简体中文弹窗，危险操作（卸载、一键还原）使用危险色确认按钮。
- **MOD 库表格列**：从左到右固定为「启用状态图标 | 批量复选框 | 序号（手动排序显示拖拽把手） | 名称（单击行内编辑） | 分类（多选） | 替换信息（点击改绑，已启用只读） | 备注（行内编辑） | 行内操作按钮」。
- **浏览与部署分离**：搜索、筛选、分类编辑、浏览排序与手动拖拽只影响展示，绝不改变 `conflict-orders.json` 覆盖优先级。
- **AcuAI 交互**：工具执行过程折叠为简短中文状态，不暴露原始 JSON/函数名；流式输出支持实时 Markdown 渲染（禁用原始 HTML 和远程图片，外部链接交由系统浏览器打开）；待确认计划卡片留在对话时间线原位。
- **简体中文优先**：游戏物品、装备与模型优先展示官方简体中文（可在设置页切换游戏名称为繁體中文），防具联调与提示优先使用玩家熟悉的 `pl` 编号（如 `pl003_0000`）。
