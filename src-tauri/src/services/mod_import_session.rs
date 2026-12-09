//! 统一 MOD 导入会话服务（解包 → 统一分析树 → 用户确认/编辑 → 一次性执行导入）。
//!
//! 设计目标：
//! 1. 将文件夹、单压缩包、多压缩包、嵌套压缩包、多分支变体、游戏根目录加载器（AsteraLoader / SPL / Stracker / ReShade）
//!    与非游戏杂项文件全部收敛到同一套两阶段管线：`analyze_import_sources` → `execute_import_session`。
//! 2. 先按文件目标路径与语义分类，再判断单 MOD / 多分支 / 合集形态，避免将 `AsteraLoader/plugins` 等同级加载器目录误拆成第二分支。
//! 3. 所有非游戏附带文件（无论位于 `nativePC` 内还是外）均向用户透明展示并允许自由勾选，绝不静默丢弃。

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::*;

const SESSION_META_FILE_NAME: &str = ".acumod-session.json";
const MAX_PREVIEW_FILES_PER_UNIT: usize = 5000;

/// 单个待导入文件的分类与目标路径描述。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPlanFile {
    pub source_path: String,
    pub source_relative_path: String,
    pub deploy_relative_path: String,
    /// `nativePc` | `splCSharp` | `gameRootLoader` | `nonGameExtra` | `unknownExtra`
    pub category: String,
    pub reason: String,
    pub default_selected: bool,
    pub size_bytes: u64,
}

/// 单个可导入 MOD 单元的分析计划（单 MOD 包含 1 个单元，多分支/合集包含多个单元）。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportUnitPlan {
    pub unit_id: String,
    pub suggested_name: String,
    pub relative_label: String,
    /// `nativePC` | `gameRoot` | `mixed`
    pub deploy_root: String,
    pub detection_method: String,
    pub requires_game_root_confirmation: bool,
    pub name_conflict_with: Option<String>,
    pub suggested_unique_name: String,
    pub duplicate_content_mod_name: Option<String>,
    pub recognized_targets: Vec<ModelReplacement>,
    pub suggested_category_ids: Vec<String>,
    pub suggested_new_category_names: Vec<String>,
    pub files: Vec<ImportPlanFile>,
    pub warnings: Vec<String>,
}

/// 单个输入源（一个压缩包或一个本地文件夹）的分析计划。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSourcePlan {
    pub source_id: String,
    pub original_path: String,
    pub display_name: String,
    /// `archive` | `folder`
    pub source_kind: String,
    /// `single` | `variants` | `collection` | `empty` | `error`
    pub package_kind: String,
    pub suggested_as_branch_group: bool,
    pub suggested_group_name: String,
    pub units: Vec<ImportUnitPlan>,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}

/// 一次导入会话的完整分析结果。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSessionPlan {
    pub session_id: String,
    pub items: Vec<ImportSourcePlan>,
    pub warnings: Vec<String>,
}

/// 用户确认导入时勾选的单个文件条目。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSelectedFileDecision {
    pub source_path: String,
    pub source_relative_path: String,
    pub deploy_relative_path: String,
}

/// 用户对单个 MOD 单元的最终确认决策（含改名、标签、备注与文件勾选）。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportUnitDecision {
    #[allow(dead_code)]
    pub unit_id: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub category_ids: Vec<String>,
    #[serde(default = "default_true")]
    pub use_auto_categories: bool,
    #[serde(default)]
    pub allow_game_root: bool,
    pub files: Vec<ImportSelectedFileDecision>,
}

/// 用户对单个输入源的最终确认决策。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSourceDecision {
    pub source_id: String,
    pub original_path: String,
    #[serde(default)]
    pub as_branch_group: bool,
    #[serde(default)]
    pub group_name: Option<String>,
    pub units: Vec<ImportUnitDecision>,
}

/// 执行统一导入会话的请求载荷。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteImportSessionRequest {
    pub session_id: String,
    pub sources: Vec<ImportSourceDecision>,
}

/// 单个输入源执行导入后的结果明细。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutedImportSourceResult {
    pub source_id: String,
    pub display_name: String,
    pub group: Option<ModBranchGroup>,
    pub installed_mods: Vec<ModInstallResult>,
}

/// 执行统一导入会话的汇总结果。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteImportSessionResult {
    pub session_id: String,
    pub sources: Vec<ExecutedImportSourceResult>,
    pub installed_count: usize,
    pub total_file_count: usize,
    pub warnings: Vec<String>,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportSessionMeta {
    session_id: String,
    allowed_roots: Vec<String>,
}

fn default_true() -> bool {
    true
}

/// 分析一个或多个本地压缩包/文件夹，生成统一导入会话计划（不写入 MOD 库与游戏目录）。
pub fn analyze_import_sources_with_progress(
    app: &tauri::AppHandle,
    raw_paths: Vec<String>,
    progress: &OperationReporter,
) -> Result<ImportSessionPlan, String> {
    if raw_paths.is_empty() {
        return Err("请至少选择一个压缩包或 MOD 文件夹。".to_string());
    }

    let paths = library_paths(app)?;
    ensure_library_directories(&paths)?;
    initialize_import_staging(&paths)?;
    clear_import_staging(&paths.import_staging_path)?;

    let session_id = format!("session-{}", unique_mod_id("import")?);
    let session_dir = paths.import_staging_path.join(&session_id);
    fs::create_dir_all(&session_dir).map_err(|error| {
        format!(
            "无法创建导入会话暂存目录 {}：{error}",
            session_dir.display()
        )
    })?;

    let existing_manifests = load_all_installed_manifests(&paths.installed_path)?;
    let category_store =
        load_or_initialize_mod_category_store_for_installed_root(&paths.installed_path)?;

    let mut allowed_roots = vec![canonical_or_raw(&session_dir)];
    let mut items = Vec::new();
    let session_warnings = Vec::new();
    let mut seen_input_keys = HashSet::new();

    for (index, raw_path) in raw_paths.iter().enumerate() {
        let normalized = normalize_user_path(raw_path);
        let input_key = normalized_fs_key(&path_to_string(&normalized));
        if !seen_input_keys.insert(input_key) {
            continue;
        }
        let source_id = format!("src-{:02}", index + 1);
        let display_name = derive_mod_name(&normalized);
        progress.report(
            "正在分析导入来源",
            index,
            Some(raw_paths.len()),
            Some(display_name.clone()),
        );

        let metadata = match fs::metadata(&normalized) {
            Ok(meta) => meta,
            Err(error) => {
                items.push(ImportSourcePlan {
                    source_id,
                    original_path: path_to_string(&normalized),
                    display_name,
                    source_kind: "folder".to_string(),
                    package_kind: "error".to_string(),
                    suggested_as_branch_group: false,
                    suggested_group_name: String::new(),
                    units: Vec::new(),
                    warnings: Vec::new(),
                    error: Some(format!("无法访问路径：{error}")),
                });
                continue;
            }
        };

        if metadata.is_dir() {
            allowed_roots.push(canonical_or_raw(&normalized));
            let nested_extract_root = session_dir.join(format!("{source_id}-nested"));
            let plan = analyze_directory_source(
                Some(app),
                &source_id,
                &normalized,
                &normalized,
                &nested_extract_root,
                "folder",
                &display_name,
                &existing_manifests,
                &category_store,
                progress,
            );
            items.push(plan);
        } else if metadata.is_file() && is_supported_archive_path(&normalized) {
            let extract_dir = session_dir.join(format!("{source_id}-extract"));
            if let Err(error) = fs::create_dir_all(&extract_dir) {
                items.push(ImportSourcePlan {
                    source_id,
                    original_path: path_to_string(&normalized),
                    display_name,
                    source_kind: "archive".to_string(),
                    package_kind: "error".to_string(),
                    suggested_as_branch_group: false,
                    suggested_group_name: String::new(),
                    units: Vec::new(),
                    warnings: Vec::new(),
                    error: Some(format!("无法创建解包目录：{error}")),
                });
                continue;
            }
            if let Err(error) =
                extract_archive_with_bundled_7zip(app, &normalized, &extract_dir, progress)
            {
                let _ = fs::remove_dir_all(&extract_dir);
                items.push(ImportSourcePlan {
                    source_id,
                    original_path: path_to_string(&normalized),
                    display_name,
                    source_kind: "archive".to_string(),
                    package_kind: "error".to_string(),
                    suggested_as_branch_group: false,
                    suggested_group_name: String::new(),
                    units: Vec::new(),
                    warnings: Vec::new(),
                    error: Some(concise_archive_error(&error)),
                });
                continue;
            }
            let nested_extract_root = session_dir.join(format!("{source_id}-nested"));
            let plan = analyze_directory_source(
                Some(app),
                &source_id,
                &normalized,
                &extract_dir,
                &nested_extract_root,
                "archive",
                &display_name,
                &existing_manifests,
                &category_store,
                progress,
            );
            items.push(plan);
        } else {
            items.push(ImportSourcePlan {
                source_id,
                original_path: path_to_string(&normalized),
                display_name,
                source_kind: "archive".to_string(),
                package_kind: "error".to_string(),
                suggested_as_branch_group: false,
                suggested_group_name: String::new(),
                units: Vec::new(),
                warnings: Vec::new(),
                error: Some("仅支持文件夹或 .zip / .7z / .rar 压缩包。".to_string()),
            });
        }
    }

    if items.is_empty() {
        let _ = fs::remove_dir_all(&session_dir);
        return Err("没有可分析的有效导入路径。".to_string());
    }

    // 同一批导入队列内部的同名冲突也提前检测并提示，避免后一项覆写或撞名。
    mark_in_session_name_collisions(&mut items, &existing_manifests);

    let meta = ImportSessionMeta {
        session_id: session_id.clone(),
        allowed_roots,
    };
    let meta_json = serde_json::to_string_pretty(&meta)
        .map_err(|error| format!("无法序列化导入会话元数据：{error}"))?;
    fs::write(session_dir.join(SESSION_META_FILE_NAME), meta_json)
        .map_err(|error| format!("无法写入导入会话元数据：{error}"))?;

    progress.report("导入分析完成", items.len(), Some(items.len()), None);

    Ok(ImportSessionPlan {
        session_id,
        items,
        warnings: session_warnings,
    })
}

/// 取消并清理指定导入会话的暂存目录。
pub fn cancel_import_session(app: &tauri::AppHandle, session_id: String) -> Result<(), String> {
    validate_session_id(&session_id)?;
    let paths = library_paths(app)?;
    let session_dir = paths.import_staging_path.join(&session_id);
    if session_dir.exists() {
        fs::remove_dir_all(&session_dir)
            .map_err(|error| format!("无法清理导入暂存目录 {}：{error}", session_dir.display()))?;
    }
    Ok(())
}

/// 按用户在导入确认弹窗中最终确认的名称、标签、备注与文件勾选执行导入，并在完成后清理会话暂存目录。
pub fn execute_import_session_with_progress(
    app: &tauri::AppHandle,
    request: ExecuteImportSessionRequest,
    progress: &OperationReporter,
) -> Result<ExecuteImportSessionResult, String> {
    validate_session_id(&request.session_id)?;
    if request.sources.is_empty() {
        return Err("请至少保留一个要导入的 MOD。".to_string());
    }

    let paths = library_paths(app)?;
    ensure_library_directories(&paths)?;
    let session_dir = paths.import_staging_path.join(&request.session_id);
    let meta_path = session_dir.join(SESSION_META_FILE_NAME);
    let meta_json = fs::read_to_string(&meta_path)
        .map_err(|_| "导入会话已过期或被清理，请重新拖入或选择文件。".to_string())?;
    let meta: ImportSessionMeta =
        serde_json::from_str(&meta_json).map_err(|error| format!("导入会话元数据损坏：{error}"))?;
    let allowed_roots = meta
        .allowed_roots
        .iter()
        .map(PathBuf::from)
        .collect::<Vec<_>>();

    let mut result = execute_import_decisions_into(
        &paths.installed_path,
        Some(&paths),
        &allowed_roots,
        &request,
        progress,
    )?;

    if session_dir.exists() {
        if let Err(error) = fs::remove_dir_all(&session_dir) {
            result.warnings.push(format!(
                "导入已完成，但清理暂存目录失败：{}（{error}）",
                session_dir.display()
            ));
        }
    }

    Ok(result)
}

fn execute_import_decisions_into(
    installed_root: &Path,
    workspace_paths: Option<&LibraryPaths>,
    allowed_roots: &[PathBuf],
    request: &ExecuteImportSessionRequest,
    progress: &OperationReporter,
) -> Result<ExecuteImportSessionResult, String> {
    let mut existing_names = load_all_installed_manifests(installed_root)?
        .into_iter()
        .map(|ctx| ctx.manifest.name.trim().to_ascii_lowercase())
        .collect::<HashSet<_>>();

    // 先对所有选中的单元做参数与路径合法性校验，避免中途失败留下半成品。
    let mut total_units = 0usize;
    let mut total_files = 0usize;
    let mut batch_names = HashSet::new();
    for source in &request.sources {
        for unit in &source.units {
            let trimmed_name = validate_import_mod_name(&unit.name)?;
            let name_key = trimmed_name.to_ascii_lowercase();
            if existing_names.contains(&name_key) {
                return Err(format!(
                    "MOD 名称“{trimmed_name}”与 MOD 库中已有项目重名，请修改名称后再导入。"
                ));
            }
            if !batch_names.insert(name_key) {
                return Err(format!(
                    "本次导入列表中存在重复名称“{trimmed_name}”，请区分名称后再导入。"
                ));
            }
            let _ = validate_mod_note(&unit.note)?;
            if unit.files.is_empty() {
                return Err(format!("“{trimmed_name}”未勾选任何要导入的文件。"));
            }
            let mut deploy_keys = HashSet::new();
            for file in &unit.files {
                let _ = relative_string_to_path(&file.deploy_relative_path)?;
                let source_path = normalize_user_path(&file.source_path);
                verify_source_file_allowed(&source_path, allowed_roots)?;
                let deploy_key = conflict_path_key(&file.deploy_relative_path);
                if !deploy_keys.insert(deploy_key) {
                    return Err(format!(
                        "“{trimmed_name}”勾选的文件存在目标路径重复：{}",
                        file.deploy_relative_path
                    ));
                }
            }
            let has_non_native_pc = unit.files.iter().any(|file| {
                !file
                    .deploy_relative_path
                    .replace('\\', "/")
                    .to_ascii_lowercase()
                    .starts_with("nativepc/")
            });
            if has_non_native_pc && !unit.allow_game_root {
                return Err(format!(
                    "“{trimmed_name}”包含部署到游戏根目录的文件，请先勾选根目录部署确认。"
                ));
            }
            total_units += 1;
            total_files += unit.files.len();
        }
    }

    if total_units == 0 {
        return Err("请至少勾选一个要导入的 MOD 单元。".to_string());
    }

    let mut category_store =
        load_or_initialize_mod_category_store_for_installed_root(installed_root)?;
    let mut category_store_changed = false;
    let mut newly_installed_ids = Vec::new();
    let mut source_results = Vec::new();
    let mut warnings = Vec::new();
    let mut copied_files_so_far = 0usize;

    let copy_outcome = (|| -> Result<(), String> {
        for source in &request.sources {
            if source.units.is_empty() {
                continue;
            }
            let mut installed_mods = Vec::new();
            let mut source_mod_ids = Vec::new();
            let source_display = derive_mod_name(Path::new(&source.original_path));

            for unit in &source.units {
                let mod_name = validate_import_mod_name(&unit.name)?;
                let note = validate_mod_note(&unit.note)?;
                let mod_id = unique_mod_id(&mod_name)?;
                let final_mod_path = installed_root.join(&mod_id);
                let temp_mod_path = installed_root.join(format!(".{mod_id}.tmp"));

                if temp_mod_path.exists() {
                    fs::remove_dir_all(&temp_mod_path).map_err(|error| {
                        format!("无法清理临时导入目录 {}：{error}", temp_mod_path.display())
                    })?;
                }
                fs::create_dir_all(installed_root).map_err(|error| {
                    format!("无法创建 MOD 库目录 {}：{error}", installed_root.display())
                })?;
                let content_path = temp_mod_path.join("content");
                fs::create_dir_all(&content_path).map_err(|error| {
                    format!("无法创建 MOD 内容目录 {}：{error}", content_path.display())
                })?;

                let mut installed_files = Vec::with_capacity(unit.files.len());
                for file in &unit.files {
                    let deploy_rel =
                        safe_relative_path(&relative_string_to_path(&file.deploy_relative_path)?)?;
                    let destination_path = content_path.join(relative_string_to_path(&deploy_rel)?);
                    if let Some(parent) = destination_path.parent() {
                        fs::create_dir_all(parent).map_err(|error| {
                            format!("无法创建目标目录 {}：{error}", parent.display())
                        })?;
                    }
                    fs::copy(&file.source_path, &destination_path).map_err(|error| {
                        format!(
                            "复制文件失败 {} -> {}：{error}",
                            file.source_path,
                            destination_path.display()
                        )
                    })?;
                    installed_files.push(InstalledModFile {
                        source_relative_path: file.source_relative_path.clone(),
                        deploy_relative_path: deploy_rel.clone(),
                        library_relative_path: format!("content/{deploy_rel}"),
                    });
                    copied_files_so_far += 1;
                    progress.report(
                        "正在导入 MOD 到本地库",
                        copied_files_so_far,
                        Some(total_files),
                        Some(deploy_rel),
                    );
                }

                installed_files.sort_by_key(|f| f.deploy_relative_path.to_lowercase());
                let model_replacements = recognize_model_replacements_for_library_files(
                    &installed_files,
                    &content_path,
                )?;

                let mut final_category_ids =
                    resolve_category_ids(&category_store, &unit.category_ids)?;
                if unit.use_auto_categories {
                    let (auto_ids, changed) =
                        ensure_recognition_categories(&mut category_store, &model_replacements)?;
                    if changed {
                        category_store_changed = true;
                    }
                    for auto_id in auto_ids {
                        if !final_category_ids.contains(&auto_id) {
                            final_category_ids.push(auto_id);
                        }
                    }
                }

                let effective_deploy_root = if installed_files.iter().any(|file| {
                    !file
                        .deploy_relative_path
                        .to_ascii_lowercase()
                        .starts_with("nativepc/")
                }) {
                    "gameRoot".to_string()
                } else {
                    "nativePC".to_string()
                };

                let manifest_path = temp_mod_path.join("manifest.json");
                let manifest = InstalledModManifest {
                    schema_version: CURRENT_MOD_MANIFEST_SCHEMA_VERSION,
                    id: mod_id.clone(),
                    name: mod_name.clone(),
                    display_name: None,
                    note,
                    category_ids: final_category_ids,
                    category_override: None,
                    source_path: source.original_path.clone(),
                    legacy_sources: Vec::new(),
                    content_root_path: source.original_path.clone(),
                    detection_method: "unifiedImportSession".to_string(),
                    deploy_root: effective_deploy_root,
                    installed_at_unix_seconds: unix_seconds_now()?,
                    enabled: false,
                    partially_overridden: false,
                    file_count: installed_files.len(),
                    files: installed_files.clone(),
                    model_replacements: model_replacements.clone(),
                    model_remaps: Vec::new(),
                    deployment_exclusions: Vec::new(),
                    deployed_files: Vec::new(),
                };
                let manifest_json = serde_json::to_string_pretty(&manifest)
                    .map_err(|error| format!("无法序列化 MOD 清单：{error}"))?;
                fs::write(&manifest_path, manifest_json).map_err(|error| {
                    format!("无法写入 MOD 清单 {}：{error}", manifest_path.display())
                })?;

                fs::rename(&temp_mod_path, &final_mod_path).map_err(|error| {
                    let _ = fs::remove_dir_all(&temp_mod_path);
                    format!(
                        "无法完成 MOD 目录落盘 {}：{error}",
                        final_mod_path.display()
                    )
                })?;

                existing_names.insert(mod_name.to_ascii_lowercase());
                newly_installed_ids.push(mod_id.clone());
                source_mod_ids.push(mod_id.clone());

                if let Some(paths) = workspace_paths {
                    if let Err(error) = update_workspace_snapshot_after_import(paths, &mod_id) {
                        warnings.push(format!("更新工作区快照失败：{error}"));
                    }
                }

                installed_mods.push(ModInstallResult {
                    mod_id: mod_id.clone(),
                    name: mod_name,
                    already_installed: false,
                    mod_path: path_to_string(&final_mod_path),
                    content_path: path_to_string(&final_mod_path.join("content")),
                    manifest_path: path_to_string(&final_mod_path.join("manifest.json")),
                    file_count: installed_files.len(),
                    files: installed_files,
                    model_replacements,
                    message: "MOD 已导入本地库。".to_string(),
                });
            }

            let group = if source.as_branch_group && source_mod_ids.len() >= 2 {
                let fallback_group_name = source_display.clone();
                let name = validate_mod_branch_group_name(
                    source
                        .group_name
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(&fallback_group_name),
                )?;
                let (created_group, all_groups) =
                    create_mod_branch_group_from(installed_root, name, source_mod_ids)?;
                if let Some(paths) = workspace_paths {
                    if let Err(error) = update_workspace_branch_groups_snapshot(paths, &all_groups)
                    {
                        warnings.push(format!("更新分支组快照失败：{error}"));
                    }
                }
                Some(created_group)
            } else {
                None
            };

            source_results.push(ExecutedImportSourceResult {
                source_id: source.source_id.clone(),
                display_name: source_display,
                group,
                installed_mods,
            });
        }

        if category_store_changed {
            let categories_path = mod_category_store_path(installed_root)
                .ok_or_else(|| "无法确定分类数据目录。".to_string())?;
            save_mod_category_store(&categories_path, &category_store)?;
        }
        Ok(())
    })();

    if let Err(error) = copy_outcome {
        for mod_id in newly_installed_ids {
            let _ = fs::remove_dir_all(installed_root.join(mod_id));
        }
        invalidate_workspace_snapshot(installed_root);
        return Err(error);
    }

    let installed_count = source_results
        .iter()
        .map(|s| s.installed_mods.len())
        .sum::<usize>();
    let total_file_count = source_results
        .iter()
        .flat_map(|s| s.installed_mods.iter())
        .map(|m| m.file_count)
        .sum::<usize>();
    let message = if installed_count == 1 {
        let only = &source_results[0].installed_mods[0];
        format!("已导入「{}」（共 {} 个文件）。", only.name, only.file_count)
    } else {
        format!("已导入 {installed_count} 个 MOD（共 {total_file_count} 个文件）。")
    };

    Ok(ExecuteImportSessionResult {
        session_id: request.session_id.clone(),
        sources: source_results,
        installed_count,
        total_file_count,
        warnings,
        message,
    })
}

/// 分析单个目录来源（可以是用户原始文件夹或已解包的压缩包目录）。
#[allow(clippy::too_many_arguments)]
fn analyze_directory_source(
    app: Option<&tauri::AppHandle>,
    source_id: &str,
    original_path: &Path,
    work_dir: &Path,
    nested_extract_root: &Path,
    source_kind: &str,
    display_name: &str,
    existing_manifests: &[InstalledManifestContext],
    category_store: &ModCategoryStore,
    progress: &OperationReporter,
) -> ImportSourcePlan {
    let mut warnings = Vec::new();

    // 1. 检查内嵌压缩包：如果整个目录里只有 1 个内嵌压缩包（无其他有效游戏文件），自动解包剥壳，不再误判成多分支！
    let nested_archives = match collect_nested_archives(work_dir) {
        Ok(list) => list,
        Err(error) => {
            return error_source_plan(source_id, original_path, display_name, source_kind, error);
        }
    };

    if !nested_archives.is_empty() {
        if let Some(app_handle) = app {
            let has_outer_game_files = has_any_non_archive_non_junk_file(work_dir).unwrap_or(true);
            if nested_archives.len() == 1 && !has_outer_game_files {
                let single_nested = &nested_archives[0];
                let dest = nested_extract_root.join("01-unwrapped");
                if fs::create_dir_all(&dest).is_ok() {
                    match extract_archive_with_bundled_7zip(
                        app_handle,
                        single_nested,
                        &dest,
                        progress,
                    ) {
                        Ok(()) => {
                            let mut inner = analyze_directory_source(
                                Some(app_handle),
                                source_id,
                                original_path,
                                &dest,
                                &nested_extract_root.join("depth-2"),
                                source_kind,
                                display_name,
                                existing_manifests,
                                category_store,
                                progress,
                            );
                            // 顺便把外层伴随的 README / 预览图等附带文件挂到唯一单元上，确保不静默丢失。
                            if inner.units.len() == 1 {
                                if let Ok(outer_extras) =
                                    collect_non_archive_extra_files_in_dir(work_dir)
                                {
                                    for extra in outer_extras {
                                        if !inner.units[0]
                                            .files
                                            .iter()
                                            .any(|f| f.source_path == extra.source_path)
                                        {
                                            inner.units[0].files.push(extra);
                                        }
                                    }
                                }
                            }
                            return inner;
                        }
                        Err(error) => {
                            warnings.push(format!(
                                "内嵌压缩包解包失败：{}",
                                concise_archive_error(&error)
                            ));
                        }
                    }
                }
            } else {
                // 多个内嵌压缩包（或外层游戏文件 + 内嵌子包）→ 展开为多单元（默认按合集独立导入，用户可切换分支组）
                return analyze_nested_collection_source(
                    app_handle,
                    source_id,
                    original_path,
                    work_dir,
                    nested_extract_root,
                    source_kind,
                    display_name,
                    &nested_archives,
                    has_outer_game_files,
                    existing_manifests,
                    category_store,
                    warnings,
                    progress,
                );
            }
        }
    }

    // 2. 自动剥离无意义单层套壳文件夹（例如 `ModName-123/ModName/nativePC/...`），同时保留套壳外层附带的说明/杂项文件。
    let (effective_root, outer_non_game_files) = unwrap_single_wrapper_dir(work_dir);

    // 3. 检测 MOD 内容候选根（已跳过 AsteraLoader/、reshade-shaders/、SPL/、__MACOSX/）。
    let scan = match scan_directories(&effective_root, progress) {
        Ok(result) => result,
        Err(error) => {
            return error_source_plan(source_id, original_path, display_name, source_kind, error);
        }
    };
    warnings.extend(scan.warnings);

    let candidates = detect_candidates(&effective_root, &scan.directories);

    if candidates.len() <= 1 {
        let unit = match build_single_unit_plan(
            format!("{source_id}-u1"),
            display_name.to_string(),
            String::new(),
            &effective_root,
            candidates.first(),
            &outer_non_game_files,
            existing_manifests,
            category_store,
            &warnings,
        ) {
            Ok(Some(unit)) => unit,
            Ok(None) => {
                return ImportSourcePlan {
                    source_id: source_id.to_string(),
                    original_path: path_to_string(original_path),
                    display_name: display_name.to_string(),
                    source_kind: source_kind.to_string(),
                    package_kind: "empty".to_string(),
                    suggested_as_branch_group: false,
                    suggested_group_name: display_name.to_string(),
                    units: Vec::new(),
                    warnings,
                    error: Some("未在此目录或压缩包内找到任何文件。".to_string()),
                };
            }
            Err(error) => {
                return error_source_plan(
                    source_id,
                    original_path,
                    display_name,
                    source_kind,
                    error,
                );
            }
        };

        return ImportSourcePlan {
            source_id: source_id.to_string(),
            original_path: path_to_string(original_path),
            display_name: display_name.to_string(),
            source_kind: source_kind.to_string(),
            package_kind: "single".to_string(),
            suggested_as_branch_group: false,
            suggested_group_name: display_name.to_string(),
            units: vec![unit],
            warnings,
            error: None,
        };
    }

    // 4. 多候选分支（例如：主版本 + 无披风版本 + 异色版本）
    let mut units = Vec::new();
    for (idx, candidate) in candidates.iter().enumerate() {
        let unit_id = format!("{source_id}-u{}", idx + 1);
        let rel_label = candidate
            .root_path
            .strip_prefix(&effective_root)
            .map(path_to_string)
            .unwrap_or_else(|_| path_to_string(&candidate.root_path));
        let branch_name =
            derive_branch_display_name(display_name, &effective_root, &candidate.root_path);

        // 若该分支位于独立的子文件夹内（如 OptionA/nativePC），将其父文件夹作为扫描根，
        // 让分支内同级的 AsteraLoader/、README.txt 等附带文件也完整透出到该分支的文件列表里。
        let unit_scope_root = branch_scope_root(&effective_root, candidate, &candidates);

        match build_single_unit_plan(
            unit_id,
            branch_name,
            rel_label,
            &unit_scope_root,
            Some(candidate),
            &[],
            existing_manifests,
            category_store,
            &[],
        ) {
            Ok(Some(unit)) => units.push(unit),
            Ok(None) => {}
            Err(error) => warnings.push(format!("解析分支失败：{error}")),
        }
    }

    if units.is_empty() {
        return ImportSourcePlan {
            source_id: source_id.to_string(),
            original_path: path_to_string(original_path),
            display_name: display_name.to_string(),
            source_kind: source_kind.to_string(),
            package_kind: "empty".to_string(),
            suggested_as_branch_group: false,
            suggested_group_name: display_name.to_string(),
            units: Vec::new(),
            warnings,
            error: Some("所有候选分支均为空目录。".to_string()),
        };
    }

    let suggested_as_branch_group = should_suggest_branch_group(&units);
    ImportSourcePlan {
        source_id: source_id.to_string(),
        original_path: path_to_string(original_path),
        display_name: display_name.to_string(),
        source_kind: source_kind.to_string(),
        package_kind: if units.len() > 1 {
            "variants".to_string()
        } else {
            "single".to_string()
        },
        suggested_as_branch_group,
        suggested_group_name: display_name.to_string(),
        units,
        warnings,
        error: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn analyze_nested_collection_source(
    app: &tauri::AppHandle,
    source_id: &str,
    original_path: &Path,
    work_dir: &Path,
    nested_extract_root: &Path,
    source_kind: &str,
    display_name: &str,
    nested_archives: &[PathBuf],
    has_outer_game_files: bool,
    existing_manifests: &[InstalledManifestContext],
    category_store: &ModCategoryStore,
    mut warnings: Vec<String>,
    progress: &OperationReporter,
) -> ImportSourcePlan {
    let mut units = Vec::new();
    let mut unit_counter = 0usize;

    // 外层本身若也包含游戏文件（除内嵌压缩包外），先作为一个单元
    if has_outer_game_files {
        let (effective_root, outer_extras) = unwrap_single_wrapper_dir(work_dir);
        if let Ok(scan) = scan_directories(&effective_root, progress) {
            let candidates = detect_candidates(&effective_root, &scan.directories);
            if let Ok(Some(mut unit)) = build_single_unit_plan(
                format!("{source_id}-u0"),
                format!("{display_name}（主目录）"),
                "主目录".to_string(),
                &effective_root,
                candidates.first(),
                &outer_extras,
                existing_manifests,
                category_store,
                &[],
            ) {
                // 剔除外层单元里的内嵌压缩包文件本身（它们已经在下方展开为独立单元）
                unit.files
                    .retain(|file| !is_supported_archive_path(Path::new(&file.source_path)));
                if !unit.files.is_empty() {
                    units.push(unit);
                }
            }
        }
    }

    let capped = nested_archives.len().min(NESTED_ARCHIVE_MAX_COUNT);
    if nested_archives.len() > NESTED_ARCHIVE_MAX_COUNT {
        warnings.push(format!(
            "内嵌压缩包超过 {NESTED_ARCHIVE_MAX_COUNT} 个，仅展开了前 {NESTED_ARCHIVE_MAX_COUNT} 个。"
        ));
    }

    for (idx, archive_path) in nested_archives.iter().take(capped).enumerate() {
        let nested_name = derive_mod_name(archive_path);
        let dest = nested_extract_root.join(format!("{:02}-{}", idx + 1, slugify(&nested_name)));
        if let Err(error) = fs::create_dir_all(&dest) {
            warnings.push(format!("无法创建子包解包目录 {nested_name}：{error}"));
            continue;
        }
        progress.report(
            "正在解包内嵌子压缩包",
            idx + 1,
            Some(capped),
            Some(nested_name.clone()),
        );
        if let Err(error) = extract_archive_with_bundled_7zip(app, archive_path, &dest, progress) {
            warnings.push(format!(
                "子压缩包 {nested_name} 解包失败：{}",
                concise_archive_error(&error)
            ));
            let _ = fs::remove_dir_all(&dest);
            continue;
        }

        let sub_plan = analyze_directory_source(
            None, // 内嵌子包最多展开两层，避免无限递归
            &format!("{source_id}-n{}", idx + 1),
            archive_path,
            &dest,
            &dest.join(".nested-unused"),
            "archive",
            &nested_name,
            existing_manifests,
            category_store,
            progress,
        );
        warnings.extend(sub_plan.warnings);
        for mut unit in sub_plan.units {
            unit_counter += 1;
            unit.unit_id = format!("{source_id}-u{unit_counter}");
            if unit.relative_label.is_empty() {
                unit.relative_label = nested_name.clone();
            } else {
                unit.relative_label = format!("{nested_name} > {}", unit.relative_label);
            }
            units.push(unit);
        }
    }

    if units.is_empty() {
        return ImportSourcePlan {
            source_id: source_id.to_string(),
            original_path: path_to_string(original_path),
            display_name: display_name.to_string(),
            source_kind: source_kind.to_string(),
            package_kind: "empty".to_string(),
            suggested_as_branch_group: false,
            suggested_group_name: display_name.to_string(),
            units: Vec::new(),
            warnings,
            error: Some("内嵌压缩包中未找到可导入的文件。".to_string()),
        };
    }

    let suggested_as_branch_group = units.len() > 1 && should_suggest_branch_group(&units);
    ImportSourcePlan {
        source_id: source_id.to_string(),
        original_path: path_to_string(original_path),
        display_name: display_name.to_string(),
        source_kind: source_kind.to_string(),
        package_kind: if units.len() > 1 {
            "collection".to_string()
        } else {
            "single".to_string()
        },
        suggested_as_branch_group,
        suggested_group_name: display_name.to_string(),
        units,
        warnings,
        error: None,
    }
}

/// 为单个 MOD 单元构建完整文件分类清单、模型识别结果、推荐标签与重复检测。
#[allow(clippy::too_many_arguments)]
fn build_single_unit_plan(
    unit_id: String,
    suggested_name: String,
    relative_label: String,
    scope_root: &Path,
    candidate: Option<&Candidate>,
    outer_non_game_files: &[ImportPlanFile],
    existing_manifests: &[InstalledManifestContext],
    category_store: &ModCategoryStore,
    extra_warnings: &[String],
) -> Result<Option<ImportUnitPlan>, String> {
    let mut all_files = Vec::new();
    let mut warnings = extra_warnings.to_vec();
    let mut requires_game_root_confirmation = false;
    let detection_method;

    if let Some(cand) = candidate {
        detection_method = cand.detection_method.to_string();
        let pack_base = cand
            .root_path
            .parent()
            .filter(|parent| parent.starts_with(scope_root))
            .unwrap_or(scope_root);

        let raw_entries = collect_all_files_under(scope_root)?;
        for file_path in raw_entries {
            let size_bytes = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
            let source_rel = safe_relative_path(
                file_path
                    .strip_prefix(scope_root)
                    .map_err(|e| format!("无法计算相对路径 {}：{e}", file_path.display()))?,
            )?;

            if file_path.starts_with(&cand.root_path) {
                let rel_in_cand =
                    safe_relative_path(file_path.strip_prefix(&cand.root_path).map_err(|e| {
                        format!("无法计算候选内相对路径 {}：{e}", file_path.display())
                    })?)?;
                let deploy_rel = match &cand.deploy_root {
                    DeployRoot::NativePc => format!("nativePC/{rel_in_cand}"),
                    DeployRoot::NativePcChild(child) => format!("nativePC/{child}/{rel_in_cand}"),
                    DeployRoot::NativePcNested(prefix) => {
                        format!("nativePC/{prefix}/{rel_in_cand}")
                    }
                    DeployRoot::GameRoot => rel_in_cand.clone(),
                };
                if is_non_game_extra_path(&rel_in_cand) {
                    all_files.push(ImportPlanFile {
                        source_path: path_to_string(&file_path),
                        source_relative_path: source_rel,
                        deploy_relative_path: deploy_rel,
                        category: "nonGameExtra".to_string(),
                        reason:
                            "MOD 目录内的说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）"
                                .to_string(),
                        default_selected: false,
                        size_bytes,
                    });
                } else {
                    let (cat, reason) = match &cand.deploy_root {
                        DeployRoot::NativePcNested(_) => (
                            "splCSharp",
                            "识别为 SharpPluginLoader (SPL) C# 插件文件，将自动部署到 nativePC/plugins/CSharp/",
                        ),
                        _ => ("nativePc", "标准 MHW nativePC 资源文件"),
                    };
                    all_files.push(ImportPlanFile {
                        source_path: path_to_string(&file_path),
                        source_relative_path: source_rel,
                        deploy_relative_path: deploy_rel,
                        category: cat.to_string(),
                        reason: reason.to_string(),
                        default_selected: true,
                        size_bytes,
                    });
                }
            } else {
                // 标准内容根目录之外的伴随文件（同级加载器 / 说明文档 / 其他外层文件）
                let deploy_rel = if let Ok(rel_to_pack) = file_path.strip_prefix(pack_base) {
                    safe_relative_path(rel_to_pack)?
                } else {
                    source_rel.clone()
                };
                if is_non_game_extra_path(&deploy_rel) || is_non_game_extra_path(&source_rel) {
                    all_files.push(ImportPlanFile {
                        source_path: path_to_string(&file_path),
                        source_relative_path: source_rel,
                        deploy_relative_path: deploy_rel,
                        category: "nonGameExtra".to_string(),
                        reason: "位于 MOD 内容目录之外的说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）"
                            .to_string(),
                        default_selected: false,
                        size_bytes,
                    });
                } else if let Some(loader_reason) = classify_known_game_root_loader(&deploy_rel) {
                    all_files.push(ImportPlanFile {
                        source_path: path_to_string(&file_path),
                        source_relative_path: source_rel,
                        deploy_relative_path: deploy_rel,
                        category: "gameRootLoader".to_string(),
                        reason: loader_reason.to_string(),
                        default_selected: true,
                        size_bytes,
                    });
                } else {
                    all_files.push(ImportPlanFile {
                        source_path: path_to_string(&file_path),
                        source_relative_path: source_rel,
                        deploy_relative_path: deploy_rel,
                        category: "unknownExtra".to_string(),
                        reason: "位于标准 nativePC 目录之外的文件，默认不导入；如确认属于游戏根目录文件可手动勾选"
                            .to_string(),
                        default_selected: false,
                        size_bytes,
                    });
                }
            }
        }
    } else {
        // 无 nativePC 结构 → 按游戏根目录解析并要求用户勾选根目录部署确认
        detection_method = "gameRootPack".to_string();
        requires_game_root_confirmation = true;

        let raw_entries = collect_all_files_under(scope_root)?;
        let has_known_loader = raw_entries.iter().any(|p| {
            p.strip_prefix(scope_root)
                .ok()
                .and_then(|r| safe_relative_path(r).ok())
                .is_some_and(|rel| classify_known_game_root_loader(&rel).is_some())
        });
        let has_any_non_junk = raw_entries.iter().any(|p| {
            p.strip_prefix(scope_root)
                .ok()
                .and_then(|r| safe_relative_path(r).ok())
                .is_some_and(|rel| !is_non_game_extra_path(&rel))
        });

        for file_path in raw_entries {
            let size_bytes = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
            let rel = safe_relative_path(
                file_path
                    .strip_prefix(scope_root)
                    .map_err(|e| format!("无法计算相对路径 {}：{e}", file_path.display()))?,
            )?;
            if has_any_non_junk && is_non_game_extra_path(&rel) {
                all_files.push(ImportPlanFile {
                    source_path: path_to_string(&file_path),
                    source_relative_path: rel.clone(),
                    deploy_relative_path: rel,
                    category: "nonGameExtra".to_string(),
                    reason: "说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）".to_string(),
                    default_selected: false,
                    size_bytes,
                });
            } else if let Some(loader_reason) = classify_known_game_root_loader(&rel) {
                all_files.push(ImportPlanFile {
                    source_path: path_to_string(&file_path),
                    source_relative_path: rel.clone(),
                    deploy_relative_path: rel,
                    category: "gameRootLoader".to_string(),
                    reason: loader_reason.to_string(),
                    default_selected: true,
                    size_bytes,
                });
            } else {
                all_files.push(ImportPlanFile {
                    source_path: path_to_string(&file_path),
                    source_relative_path: rel.clone(),
                    deploy_relative_path: rel,
                    category: "unknownExtra".to_string(),
                    reason:
                        "未识别到 nativePC 目录，将按游戏根目录相对路径部署（需确认根目录部署）"
                            .to_string(),
                    // 纯根目录未识别包（非加载器包）里，如果只有未知游戏文件，默认勾选以免用户手工逐个点选
                    default_selected: !has_known_loader,
                    size_bytes,
                });
            }
        }
    }

    for outer in outer_non_game_files {
        if !all_files.iter().any(|f| f.source_path == outer.source_path) {
            all_files.push(outer.clone());
        }
    }

    if all_files.is_empty() {
        return Ok(None);
    }

    all_files.sort_by(|a, b| {
        category_sort_rank(&a.category)
            .cmp(&category_sort_rank(&b.category))
            .then_with(|| {
                a.deploy_relative_path
                    .to_lowercase()
                    .cmp(&b.deploy_relative_path.to_lowercase())
            })
    });
    if all_files.len() > MAX_PREVIEW_FILES_PER_UNIT {
        warnings.push(format!(
            "文件总数达到 {} 个，仅展示前 {MAX_PREVIEW_FILES_PER_UNIT} 个。",
            all_files.len()
        ));
        all_files.truncate(MAX_PREVIEW_FILES_PER_UNIT);
    }

    let default_selected_paths = all_files
        .iter()
        .filter(|f| f.default_selected)
        .map(|f| f.deploy_relative_path.clone())
        .collect::<Vec<_>>();

    let has_native_pc = default_selected_paths
        .iter()
        .any(|p| p.to_ascii_lowercase().starts_with("nativepc/"));
    let has_game_root = default_selected_paths
        .iter()
        .any(|p| !p.to_ascii_lowercase().starts_with("nativepc/"));
    let deploy_root = match (has_native_pc, has_game_root) {
        (true, true) => "mixed",
        (false, true) => "gameRoot",
        _ => "nativePC",
    }
    .to_string();

    // 预览阶段立即做模型/插件识别并推算推荐分类标签（不修改磁盘上的 categories.json）
    let recognized_targets =
        model_recognition::recognize_model_replacements(&default_selected_paths)
            .unwrap_or_default();
    let (suggested_category_ids, suggested_new_category_names) =
        simulate_suggested_categories(category_store, &recognized_targets);

    let name_conflict_with = existing_manifests
        .iter()
        .find(|ctx| {
            ctx.manifest
                .name
                .trim()
                .eq_ignore_ascii_case(suggested_name.trim())
        })
        .map(|ctx| ctx.manifest.name.clone());
    let suggested_unique_name =
        compute_unique_name(&suggested_name, existing_manifests, &HashSet::new());
    let duplicate_content_mod_name =
        find_quick_duplicate_content_mod(&all_files, existing_manifests);

    Ok(Some(ImportUnitPlan {
        unit_id,
        suggested_name,
        relative_label,
        deploy_root,
        detection_method,
        requires_game_root_confirmation,
        name_conflict_with,
        suggested_unique_name,
        duplicate_content_mod_name,
        recognized_targets,
        suggested_category_ids,
        suggested_new_category_names,
        files: all_files,
        warnings,
    }))
}

fn simulate_suggested_categories(
    category_store: &ModCategoryStore,
    model_replacements: &[ModelReplacement],
) -> (Vec<String>, Vec<String>) {
    let existing_ids = category_store
        .categories
        .iter()
        .map(|c| c.id.clone())
        .collect::<HashSet<_>>();
    let mut cloned_store = category_store.clone();
    let Ok((assigned_ids, _)) =
        ensure_recognition_categories(&mut cloned_store, model_replacements)
    else {
        return (Vec::new(), Vec::new());
    };
    let mut matched_existing = Vec::new();
    let mut new_names = Vec::new();
    let id_to_cat = cloned_store
        .categories
        .iter()
        .map(|c| (c.id.clone(), c))
        .collect::<HashMap<_, _>>();

    for id in assigned_ids {
        if existing_ids.contains(&id) {
            matched_existing.push(id);
        } else if let Some(cat) = id_to_cat.get(&id) {
            let label = if let Some(parent_id) = &cat.parent_id {
                if let Some(parent) = id_to_cat.get(parent_id) {
                    format!("{} / {}", parent.name, cat.name)
                } else {
                    cat.name.clone()
                }
            } else {
                cat.name.clone()
            };
            new_names.push(label);
        }
    }
    (matched_existing, new_names)
}

fn compute_unique_name(
    base_name: &str,
    existing_manifests: &[InstalledManifestContext],
    extra_taken: &HashSet<String>,
) -> String {
    let trimmed = base_name.trim();
    let taken = |candidate: &str| {
        let lower = candidate.to_ascii_lowercase();
        extra_taken.contains(&lower)
            || existing_manifests
                .iter()
                .any(|ctx| ctx.manifest.name.trim().to_ascii_lowercase() == lower)
    };
    if !taken(trimmed) {
        return trimmed.to_string();
    }
    for num in 2..=999 {
        let candidate = format!("{trimmed} ({num})");
        if !taken(&candidate) {
            return candidate;
        }
    }
    format!("{trimmed}（副本）")
}

fn mark_in_session_name_collisions(
    items: &mut [ImportSourcePlan],
    existing_manifests: &[InstalledManifestContext],
) {
    let mut seen_names = HashSet::new();
    for item in items.iter_mut() {
        for unit in item.units.iter_mut() {
            let lower = unit.suggested_name.trim().to_ascii_lowercase();
            if unit.name_conflict_with.is_none() && seen_names.contains(&lower) {
                unit.name_conflict_with = Some(format!("同批次导入项「{}」", unit.suggested_name));
                unit.suggested_unique_name =
                    compute_unique_name(&unit.suggested_name, existing_manifests, &seen_names);
            }
            seen_names.insert(unit.suggested_unique_name.trim().to_ascii_lowercase());
            seen_names.insert(lower);
        }
    }
}

/// 快速对比默认勾选文件集合的 `(deploy_path, file_size)`，用于预览阶段即时提示可能已安装过的重复 MOD。
fn find_quick_duplicate_content_mod(
    files: &[ImportPlanFile],
    existing_manifests: &[InstalledManifestContext],
) -> Option<String> {
    let mut candidate_sig = files
        .iter()
        .filter(|f| f.default_selected)
        .map(|f| (conflict_path_key(&f.deploy_relative_path), f.size_bytes))
        .collect::<Vec<_>>();
    if candidate_sig.is_empty() {
        return None;
    }
    candidate_sig.sort();

    for ctx in existing_manifests {
        if ctx.manifest.files.len() != candidate_sig.len() {
            continue;
        }
        let mut installed_sig = Vec::with_capacity(ctx.manifest.files.len());
        let mut ok = true;
        for f in &ctx.manifest.files {
            let path = ctx
                .mod_path
                .join(relative_string_to_path(&f.library_relative_path).ok()?);
            let Ok(meta) = fs::metadata(&path) else {
                ok = false;
                break;
            };
            installed_sig.push((conflict_path_key(&f.deploy_relative_path), meta.len()));
        }
        if !ok {
            continue;
        }
        installed_sig.sort();
        if installed_sig == candidate_sig {
            return Some(ctx.manifest.name.clone());
        }
    }
    None
}

/// 若目录仅包裹了一层普通外壳文件夹（且外壳不是 nativePC / 已知子目录 / 加载器目录），自动剥壳并收集外层非游戏附带文件。
fn unwrap_single_wrapper_dir(root: &Path) -> (PathBuf, Vec<ImportPlanFile>) {
    let mut current = root.to_path_buf();
    let mut outer_extras = Vec::new();

    for _ in 0..4 {
        let Ok(entries) = fs::read_dir(&current) else {
            break;
        };
        let mut visible_dirs = Vec::new();
        let mut non_junk_files = Vec::new();
        let mut junk_files = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if meta.is_dir() {
                if name.eq_ignore_ascii_case("__macosx") || name == ".acumod-nested" {
                    continue;
                }
                visible_dirs.push(path);
            } else if meta.is_file() {
                if is_non_game_extra_path(name) {
                    junk_files.push((path, meta.len()));
                } else {
                    non_junk_files.push(path);
                }
            }
        }

        if visible_dirs.len() != 1 || !non_junk_files.is_empty() {
            break;
        }

        let only_dir = &visible_dirs[0];
        if file_name_equals(only_dir, "nativepc")
            || file_name_equals(only_dir, "csharp")
            || common_native_pc_child_name(only_dir).is_some()
            || is_inside_known_game_root_loader_dir(&current, only_dir)
        {
            break;
        }

        for (junk_path, size_bytes) in junk_files {
            if let Ok(rel) = junk_path
                .strip_prefix(root)
                .ok()
                .and_then(|r| safe_relative_path(r).ok())
                .ok_or(())
            {
                outer_extras.push(ImportPlanFile {
                    source_path: path_to_string(&junk_path),
                    source_relative_path: rel.clone(),
                    deploy_relative_path: rel,
                    category: "nonGameExtra".to_string(),
                    reason:
                        "压缩包外层附带的说明文档、预览图或系统杂项（默认不导入，如需保留可勾选）"
                            .to_string(),
                    default_selected: false,
                    size_bytes,
                });
            }
        }

        current = only_dir.clone();
    }

    (current, outer_extras)
}

fn branch_scope_root(
    effective_root: &Path,
    candidate: &Candidate,
    all_candidates: &[Candidate],
) -> PathBuf {
    if file_name_equals(&candidate.root_path, "nativepc") {
        if let Some(parent) = candidate.root_path.parent() {
            if parent != effective_root && parent.starts_with(effective_root) {
                let owns_other_candidate = all_candidates.iter().any(|other| {
                    other.root_path != candidate.root_path && other.root_path.starts_with(parent)
                });
                if !owns_other_candidate {
                    return parent.to_path_buf();
                }
            }
        }
    }
    candidate.root_path.clone()
}

fn derive_branch_display_name(
    source_display_name: &str,
    effective_root: &Path,
    candidate_root: &Path,
) -> String {
    let raw = suggested_candidate_name(effective_root, candidate_root);
    if raw == "主版本" || raw.eq_ignore_ascii_case("nativepc") {
        format!("{source_display_name}（主版本）")
    } else {
        raw
    }
}

/// 当多个单元之间存在重叠部署路径或同一模型槽位时，默认建议作为互斥“分支组”导入；否则默认作为独立 MOD 导入。
fn should_suggest_branch_group(units: &[ImportUnitPlan]) -> bool {
    if units.len() < 2 {
        return false;
    }
    let mut seen_paths = HashSet::new();
    for unit in units {
        let mut unit_paths = HashSet::new();
        for file in &unit.files {
            if !file.default_selected {
                continue;
            }
            let key = conflict_path_key(&file.deploy_relative_path);
            if seen_paths.contains(&key) {
                return true;
            }
            unit_paths.insert(key);
        }
        seen_paths.extend(unit_paths);
    }

    let mut seen_targets = BTreeSet::new();
    for unit in units {
        let mut unit_targets = BTreeSet::new();
        for target in &unit.recognized_targets {
            if target.model_kind == "plugin" {
                continue;
            }
            let key = format!(
                "{}:{}:{}",
                target.model_kind, target.sub_kind, target.model_id
            );
            if seen_targets.contains(&key) {
                return true;
            }
            unit_targets.insert(key);
        }
        seen_targets.extend(unit_targets);
    }

    false
}

fn collect_all_files_under(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut result = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir)
            .map_err(|error| format!("无法读取目录 {}：{error}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("读取目录项失败：{error}"))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path)
                .map_err(|error| format!("读取文件属性失败 {}：{error}", path.display()))?;
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n == ".acumod-nested")
                {
                    continue;
                }
                stack.push(path);
            } else if meta.is_file() {
                result.push(path);
            }
        }
    }
    result.sort_by_key(|p| path_to_string(p).to_lowercase());
    Ok(result)
}

fn has_any_non_archive_non_junk_file(root: &Path) -> Result<bool, String> {
    for path in collect_all_files_under(root)? {
        if is_supported_archive_path(&path) {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(|r| safe_relative_path(r).ok())
            .unwrap_or_default();
        if !is_non_game_extra_path(&rel) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn collect_non_archive_extra_files_in_dir(root: &Path) -> Result<Vec<ImportPlanFile>, String> {
    let mut extras = Vec::new();
    for path in collect_all_files_under(root)? {
        if is_supported_archive_path(&path) {
            continue;
        }
        let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let rel = safe_relative_path(
            path.strip_prefix(root)
                .map_err(|e| format!("无法计算外层文件路径：{e}"))?,
        )?;
        extras.push(ImportPlanFile {
            source_path: path_to_string(&path),
            source_relative_path: rel.clone(),
            deploy_relative_path: rel,
            category: "nonGameExtra".to_string(),
            reason: "外层压缩包附带的说明文档、预览图或杂项（默认不导入，如需保留可勾选）"
                .to_string(),
            default_selected: false,
            size_bytes,
        });
    }
    Ok(extras)
}

fn category_sort_rank(category: &str) -> u8 {
    match category {
        "gameRootLoader" => 0,
        "unknownExtra" => 1,
        "nonGameExtra" => 2,
        "splCSharp" => 3,
        "nativePc" => 4,
        _ => 5,
    }
}

fn error_source_plan(
    source_id: &str,
    original_path: &Path,
    display_name: &str,
    source_kind: &str,
    error: String,
) -> ImportSourcePlan {
    ImportSourcePlan {
        source_id: source_id.to_string(),
        original_path: path_to_string(original_path),
        display_name: display_name.to_string(),
        source_kind: source_kind.to_string(),
        package_kind: "error".to_string(),
        suggested_as_branch_group: false,
        suggested_group_name: String::new(),
        units: Vec::new(),
        warnings: Vec::new(),
        error: Some(error),
    }
}

fn validate_session_id(session_id: &str) -> Result<(), String> {
    if session_id.is_empty()
        || !session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("无效的导入会话 ID。".to_string());
    }
    Ok(())
}

fn canonical_or_raw(path: &Path) -> String {
    path_to_string(&path.canonicalize().unwrap_or_else(|_| path.to_path_buf()))
}

fn verify_source_file_allowed(source_path: &Path, allowed_roots: &[PathBuf]) -> Result<(), String> {
    let canon_file = source_path.canonicalize().map_err(|error| {
        format!(
            "待导入文件不存在或无法读取 {}：{error}",
            source_path.display()
        )
    })?;
    if !canon_file.is_file() {
        return Err(format!("待导入条目不是文件：{}", source_path.display()));
    }
    let allowed = allowed_roots.iter().any(|root| {
        let canon_root = root.canonicalize().unwrap_or_else(|_| root.clone());
        canon_file.starts_with(&canon_root)
    });
    if !allowed {
        return Err(format!(
            "安全拦截：文件不在本次导入允许的来源目录内：{}",
            source_path.display()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_test_file(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    fn temp_import_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "acumod-import-session-{label}-{}",
            unique_mod_id(label).unwrap()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn analyzes_cmfm_astera_plus_nativepc_and_inside_readme_as_single_mod() {
        let root = temp_import_root("cmfm_unified");
        let source = root.join("CMFM 8856");
        let installed_root = root.join("installed");
        fs::create_dir_all(&installed_root).unwrap();

        write_test_file(&source.join("AsteraLoader/plugins/CMFM/cmfm.dll"), b"dll");
        write_test_file(&source.join("AsteraLoader/plugins/CMFM/cfg.json"), b"{}");
        write_test_file(&source.join("nativePC/common/equip/cmfm.bin"), b"bin");
        write_test_file(&source.join("nativePC/README.txt"), b"hello");

        let category_store =
            load_or_initialize_mod_category_store_for_installed_root(&installed_root).unwrap();
        let plan = analyze_directory_source(
            None,
            "src-01",
            &source,
            &source,
            &root.join("nested"),
            "folder",
            "CMFM 8856",
            &[],
            &category_store,
            &OperationReporter::default(),
        );

        assert_eq!(plan.package_kind, "single");
        assert_eq!(plan.units.len(), 1);
        let unit = &plan.units[0];
        assert_eq!(unit.suggested_name, "CMFM 8856");
        assert_eq!(unit.deploy_root, "mixed");
        assert!(!unit.requires_game_root_confirmation);
        assert_eq!(unit.files.len(), 4);

        let loader_count = unit
            .files
            .iter()
            .filter(|f| f.category == "gameRootLoader" && f.default_selected)
            .count();
        assert_eq!(loader_count, 2);

        // nativePC 内的 README.txt 也严格透出为 nonGameExtra 且默认不勾选
        let readme = unit
            .files
            .iter()
            .find(|f| f.deploy_relative_path == "nativePC/README.txt")
            .unwrap();
        assert_eq!(readme.category, "nonGameExtra");
        assert!(!readme.default_selected);

        // 执行导入并验证自定义改名、备注、以及只写入勾选文件
        let selected_files = unit
            .files
            .iter()
            .filter(|f| f.default_selected)
            .map(|f| ImportSelectedFileDecision {
                source_path: f.source_path.clone(),
                source_relative_path: f.source_relative_path.clone(),
                deploy_relative_path: f.deploy_relative_path.clone(),
            })
            .collect::<Vec<_>>();
        let exec = execute_import_decisions_into(
            &installed_root,
            None,
            std::slice::from_ref(&source),
            &ExecuteImportSessionRequest {
                session_id: "session-test".to_string(),
                sources: vec![ImportSourceDecision {
                    source_id: "src-01".to_string(),
                    original_path: path_to_string(&source),
                    as_branch_group: false,
                    group_name: None,
                    units: vec![ImportUnitDecision {
                        unit_id: unit.unit_id.clone(),
                        name: "我的自定义 CMFM".to_string(),
                        note: "自定义备注测试".to_string(),
                        category_ids: Vec::new(),
                        use_auto_categories: true,
                        allow_game_root: true,
                        files: selected_files,
                    }],
                }],
            },
            &OperationReporter::default(),
        )
        .unwrap();

        assert_eq!(exec.installed_count, 1);
        assert_eq!(exec.total_file_count, 3);
        let installed = &exec.sources[0].installed_mods[0];
        assert_eq!(installed.name, "我的自定义 CMFM");
        assert!(installed
            .files
            .iter()
            .any(|f| f.deploy_relative_path == "AsteraLoader/plugins/CMFM/cmfm.dll"));
        assert!(!installed
            .files
            .iter()
            .any(|f| f.deploy_relative_path == "nativePC/README.txt"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn unwraps_single_wrapper_dir_and_suggests_branch_group_for_overlapping_variants() {
        let root = temp_import_root("variants_unified");
        let source = root.join("ArmorPack");
        let installed_root = root.join("installed");
        fs::create_dir_all(&installed_root).unwrap();

        write_test_file(&source.join("OuterWrapper/README.txt"), b"doc");
        write_test_file(
            &source.join("OuterWrapper/WithCape/nativePC/pl/f_equip/pl072_0000/body/mod/a.mod3"),
            b"1",
        );
        write_test_file(
            &source.join("OuterWrapper/NoCape/nativePC/pl/f_equip/pl072_0000/body/mod/a.mod3"),
            b"2",
        );

        let category_store =
            load_or_initialize_mod_category_store_for_installed_root(&installed_root).unwrap();
        let plan = analyze_directory_source(
            None,
            "src-01",
            &source,
            &source,
            &root.join("nested"),
            "folder",
            "ArmorPack",
            &[],
            &category_store,
            &OperationReporter::default(),
        );

        assert_eq!(plan.package_kind, "variants");
        assert!(plan.suggested_as_branch_group);
        assert_eq!(plan.units.len(), 2);
        let names = plan
            .units
            .iter()
            .map(|u| u.suggested_name.as_str())
            .collect::<HashSet<_>>();
        assert!(names.contains("WithCape"));
        assert!(names.contains("NoCape"));

        let _ = fs::remove_dir_all(root);
    }
}
