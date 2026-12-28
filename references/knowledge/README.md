# AcuAI Built-In Docs

本目录的 `sources/` 子目录保存由 `src-tauri/src/services/agent/builtin_docs.rs` 在编译期通过 `include_str!` 嵌入的轻量只读说明文档：

- `sources/acumod-help-documents.json`：Acumod 功能与操作说明。
- `sources/modding-documents.json`：MHW MOD 常见文件结构与安全改绑边界说明。

这些文档仅在用户主动启用 AcuAI 时用于离线只读检索；传统 MOD 管理功能不依赖本目录。
