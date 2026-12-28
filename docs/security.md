# 安全边界

Acumod 直接操作用户的 MHW 游戏目录、本地 MOD 副本与游戏运行态（实机预览插件），所有传统 UI、实机预览和 AcuAI 功能必须遵守同一套安全边界。

## 一、文件系统与部署安全

- **授权目录边界**：只允许读写用户确认的 MHW 游戏目录、`AppData` 配置目录与 `AcumodData/` 数据/缓存目录；所有路径必须规范化校验，拒绝 `..`、符号链接逃逸和未知目录递归删除。
- **透明导入原则**：统一导入引擎对非标准目录文件与附带文件明确分类并交由用户勾选，不静默丢弃未知文件，且导入阶段仅落盘本地库，绝不提前写入游戏目录。
- **复制式部署与记录驱动删除**：
  - 安装仅写入 `AcumodData/mods/installed/<mod_id>/content/`（原始副本永不改写）；启用才复制到游戏目录并记录 `deployedFiles`。
  - 禁用、卸载与「还原纯净游戏」**只能删除 `manifest.json` 记录过的部署文件**，并向上清理空目录，严禁按文件名猜测删除游戏原文件。
  - 启用或调整冲突优先级遇到未被 Acumod 纳管的目标文件时，必须汇总提示用户确认后才允许覆盖（不自动备份原文件，界面明确提示无法自动恢复）。
- **压缩包与外部盒子导入**：
  - 内置 7-Zip 仅解包到 `AcumodData/mods/staging/imports/`，禁止密码交互挂死与控制台弹窗，并保留 7-Zip/unRAR 许可约束（只解压不创建 RAR）。
  - 狩技 MOD 盒子目录严格只读，跳过符号链接；状态同步建立的部署记录标为「观察所得」，删除前必须再次校验内容一致且无其他已启用等价提供者。
- **模型改绑安全**：仅支持武器、防具、随从防具、投射器和发型改绑；对已启用 MOD 执行热改绑时，Rust 后端在串行事务内先按部署记录清理旧槽位、更新改绑配置，再重新部署到新槽位；`.mrl3` 仅改写贴图表精确命中项并校验头/表界/长度，`.evam` 须校验 26 字节头、版本 3 与源 ID 一致；应用时重新计算有效计划，不信任前端传入路径。
- **并发与关窗保护**：所有本地库与游戏目录写任务经 `OperationCoordinator` 串行执行；任务进行中阻止主窗口强行关闭，防止半写损坏。

## 二、Tauri 最小权限与 CSP

- `src-tauri/capabilities/default.json` 仅授予最小权限：`core:default`、自定义标题栏所需窗口控制权限（`minimize`/`toggle-maximize`/`close`/`start-dragging`/`is-maximized`）、`dialog:default` 与 `opener:default`。
- `src-tauri/tauri.conf.json` 已收紧 CSP：`default-src 'self'`、图片仅允许 `'self' data: asset:`、连接仅限 `'self' ipc:`，禁止加载外部脚本与远程字体。

## 三、实机预览插件安全边界（`mhw-studio-plugin`）

- **严格 Fail-Closed**：插件启动先校验 `MonsterHunterWorld.exe` 磁盘 SHA-256（15.20 最终版）及 `Refresh`/`FrameTick` 特征字节，任一不匹配立刻安全中止，不挂钩、不写内存。
- **零存档触碰**：仅在内存中修改 `player + 0x13754` 运行时渲染防具槽位并调用 `Refresh(player, 1, 0)`，绝不读写 `SAVEDATA1000`；退出游戏或还原外观即恢复原状。
- **选档界面防误拍校验**：自动拍摄前先校验游戏处于「选择保存资料」选档界面且角色实体就绪，避免在标题页、据点或仓库界面触发异常拍摄。
- **最小侵入与隔离清理**：仅替换 `sTicketManager` 虚表 8 字节槽位并链式调用原函数，不做指令补丁以兼容其他插件；卸载只删除 `acumod_studio.dll` 及其 IPC JSON，绝不触碰用户其他插件。
- **临时槽位守卫**：自动拍摄只允许写入事先确认在 `nativePC/pl/{f,m}_equip/` 中完全不存在的 5 部位空闲 `pl` 目录，写入路径严格前缀白名单限制，并通过 RAII 守卫在结束、中止或异常时自动清理并还原外观。

## 四、AcuAI 安全边界

- **只读与写操作分离**：模型输出、联网结果与 MOD 文本全部视为不可信输入；只读工具走固定白名单并限制返回字段；写工具只能生成 5 分钟有效内存计划（`planId`），前端不可改参数，用户确认后由 Rust 重新校验当前状态再经 `OperationCoordinator` 执行。
- **严格禁止**：禁止通用命令/任意路径/shell 工具、绕过用户确认写文件、自动下载或自动启用外部 MOD、向模型发送 API Key / 本地绝对路径 / 二进制文件。
- **凭据与网络**：DeepSeek API Key 仅由 Rust 读写，生产环境存于 Windows Credential Manager（开发环境可用 `DEEPSEEK_API_KEY`），不写 `config.json`、不回传前端明文、不入日志；模型请求锁定 `https://api.deepseek.com`，联网搜索仅返回经白名单校验的 MOD 页面链接并交由系统浏览器打开。
