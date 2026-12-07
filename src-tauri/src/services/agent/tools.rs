use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::{
    operations::OperationReporter,
    services::{game, mod_library, model_recognition},
    storage::config,
};

use super::{
    builtin_docs, source_search, AgentActionPlan, AgentCoordinator, AgentKnowledgeEvidence,
};

const DEFAULT_RESULT_LIMIT: usize = 100;
const MAX_RESULT_LIMIT: usize = 100;
const MAX_MOD_DETAIL_FILES: usize = 40;

pub(crate) struct ToolExecution {
    pub content: String,
    pub plan: Option<AgentActionPlan>,
    pub knowledge_evidence: Vec<AgentKnowledgeEvidence>,
}

impl ToolExecution {
    fn query(content: String) -> Self {
        Self {
            content,
            plan: None,
            knowledge_evidence: Vec::new(),
        }
    }

    /// 知识来源由 Rust 按实际工具结果记录，模型无需拼接内部引用标记。
    fn knowledge_query(content: String, knowledge_evidence: Vec<AgentKnowledgeEvidence>) -> Self {
        Self {
            content,
            plan: None,
            knowledge_evidence,
        }
    }

    fn plan(plan: AgentActionPlan) -> Result<Self, String> {
        // 完整计划通过本地 Channel 交给界面；只把最小回执发回模型，避免再次上传目标清单。
        let content = serde_json::to_string(&json!({
            "ok": true,
            "planId": plan.plan_id,
            "title": plan.title,
            "targetCount": plan.target_count,
            "warningCount": plan.warnings.len(),
            "awaitingUserConfirmation": true
        }))
        .map_err(|error| format!("无法序列化 AI 操作计划：{error}"))?;
        Ok(Self {
            content,
            plan: Some(plan),
            knowledge_evidence: Vec::new(),
        })
    }
}

pub(crate) fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "search_local_mods",
                "description": "按名称、备注、分类、启用状态或替换目标搜索 Acumod 本地 MOD。支持分页；用户要求所有或全部结果时，必须从 offset 0 开始并按 nextOffset 继续查询，直到 nextOffset 为 null。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "名称、分类、备注、游戏内名称或资源 ID；可省略" },
                        "enabled": { "type": "boolean", "description": "只查询已启用或未启用 MOD；可省略" },
                        "category": { "type": "string", "description": "分类名称；可省略" },
                        "offset": { "type": "integer", "minimum": 0, "description": "分页起点；首次查询省略或传 0" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "每页数量，完整列表建议传 100" },
                        "includeDetails": { "type": "boolean", "description": "是否附带替换摘要；完整名称列表不需要开启" }
                    },
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_mod_details",
                "description": "按稳定 MOD ID 查询状态、分类、替换目标、冲突摘要和精简部署文件路径列表。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "modIds": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 1,
                            "maxItems": 10
                        }
                    },
                    "required": ["modIds"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_enabled_conflicts",
                "description": "查询当前已启用 MOD 冲突组和优先级。只有用户明确要求冲突文件时才把 includeFiles 设为 true。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "includeFiles": { "type": "boolean" }
                    },
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_game_directory_status",
                "description": "查询 MHW 游戏目录是否已经配置且有效；不会返回本地绝对路径。",
                "parameters": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "get_mod_remap_options",
                "description": "按稳定 MOD ID 查询可改绑分组和目标。模型改绑前必须先调用；query 可按游戏名称或资源 ID 缩小目标。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "modId": { "type": "string" },
                        "groupKey": { "type": "string", "description": "已知分组时传入；可省略" },
                        "query": { "type": "string", "description": "目标游戏名称或资源 ID；可省略" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 30 }
                    },
                    "required": ["modId"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_mod_action_plan",
                "description": "为已经用稳定 ID 明确选中的 MOD 创建批量启用、禁用或卸载计划。只创建计划，不直接执行。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": { "type": "string", "enum": ["enable", "disable", "uninstall"] },
                        "modIds": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 1,
                            "maxItems": 500
                        }
                    },
                    "required": ["action", "modIds"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_conflict_order_plan",
                "description": "为一个已查询的冲突组创建完整优先级计划。orderedModIds 必须包含组内全部稳定 MOD ID，数组越靠前优先级越高。只创建计划。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "groupId": { "type": "string" },
                        "orderedModIds": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 2,
                            "maxItems": 500
                        }
                    },
                    "required": ["groupId", "orderedModIds"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_model_remap_plan",
                "description": "为已禁用 MOD 的一个已查询模型分组创建改绑计划。恢复导入时目标用 restoreDefault=true；否则传精确 targetId。只创建计划。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "modId": { "type": "string" },
                        "groupKey": { "type": "string" },
                        "targetId": { "type": "string" },
                        "restoreDefault": { "type": "boolean" }
                    },
                    "required": ["modId", "groupKey"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "search_builtin_docs",
                "description": "查询 Acumod 内置使用说明（acumod-help）和 MHW MOD 基础路径/格式/改绑规则（mhw-modding）。直接返回完整条文，无需额外下载或二次读取。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "要查询的功能或 MOD 技术关键词，例如 导入、冲突、MRL3、EVAM、plugins" },
                        "domain": { "type": "string", "enum": ["acumod-help", "mhw-modding"], "description": "可选：只查询 Acumod 使用说明或 MHW MOD 规则" },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 10 }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "search_mod_sources",
                "description": "联网搜索 MHW MOD 候选页面。返回经过 Rust 页面规则校验的 Nexus Mods、踩蘑菇、3DM、哔哩哔哩、Mod DB、GitHub 或 CurseForge 链接，并标注来源类型和访问方式；不会下载文件。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "包含 MHW 游戏术语、MOD 类型和用户偏好的具体搜索条件" }
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }
            }
        }),
    ]
}

pub(crate) fn tool_label(name: &str) -> &'static str {
    match name {
        "search_local_mods" => "查询本地 MOD",
        "get_mod_details" => "读取 MOD 详情",
        "get_enabled_conflicts" => "分析启用冲突",
        "get_game_directory_status" => "检查游戏目录",
        "get_mod_remap_options" => "查询模型改绑目标",
        "create_mod_action_plan" => "生成 MOD 操作计划",
        "create_conflict_order_plan" => "生成冲突优先级计划",
        "create_model_remap_plan" => "生成模型改绑计划",
        "search_builtin_docs" => "查询内置说明与规则",
        "search_mod_sources" => "联网搜索 MOD",
        _ => "处理 AI 请求",
    }
}

pub(crate) async fn execute_tool(
    app: &AppHandle,
    coordinator: &AgentCoordinator,
    name: &str,
    arguments: &str,
) -> Result<ToolExecution, String> {
    match name {
        "search_local_mods" => {
            let args = parse_arguments::<SearchLocalModsArgs>(arguments)?;
            let snapshot = load_snapshot(app).await?;
            search_local_mods(snapshot, args).map(ToolExecution::query)
        }
        "get_mod_details" => {
            let args = parse_arguments::<GetModDetailsArgs>(arguments)?;
            let snapshot = load_snapshot(app).await?;
            get_mod_details(snapshot, args).map(ToolExecution::query)
        }
        "get_enabled_conflicts" => {
            let args = parse_arguments::<ConflictArgs>(arguments)?;
            let snapshot = load_snapshot(app).await?;
            get_enabled_conflicts(snapshot, args).map(ToolExecution::query)
        }
        "get_game_directory_status" => {
            parse_arguments::<EmptyArgs>(arguments)?;
            let status = game::get_game_directory_status(app)?;
            Ok(ToolExecution::query(
                json!({
                    "ok": true,
                    "isConfigured": status.is_configured,
                    "isValid": status.is_valid,
                    "message": status.message
                })
                .to_string(),
            ))
        }
        "get_mod_remap_options" => {
            let args = parse_arguments::<GetRemapOptionsArgs>(arguments)?;
            let worker_app = app.clone();
            let result = tauri::async_runtime::spawn_blocking(move || {
                get_mod_remap_options(&worker_app, args)
            })
            .await
            .map_err(|error| format!("模型改绑目标查询任务失败：{error}"))??;
            Ok(ToolExecution::query(result))
        }
        "create_mod_action_plan" => {
            let args = parse_arguments::<CreateModActionPlanArgs>(arguments)?;
            let worker_app = app.clone();
            let worker_coordinator = coordinator.clone();
            let plan = tauri::async_runtime::spawn_blocking(move || {
                super::create_batch_action_plan(
                    &worker_app,
                    &worker_coordinator,
                    &args.action,
                    args.mod_ids,
                )
            })
            .await
            .map_err(|error| format!("MOD 操作计划生成任务失败：{error}"))??;
            ToolExecution::plan(plan)
        }
        "create_conflict_order_plan" => {
            let args = parse_arguments::<CreateConflictOrderPlanArgs>(arguments)?;
            let worker_app = app.clone();
            let worker_coordinator = coordinator.clone();
            let plan = tauri::async_runtime::spawn_blocking(move || {
                super::create_conflict_order_plan(
                    &worker_app,
                    &worker_coordinator,
                    args.group_id,
                    args.ordered_mod_ids,
                )
            })
            .await
            .map_err(|error| format!("冲突优先级计划生成任务失败：{error}"))??;
            ToolExecution::plan(plan)
        }
        "create_model_remap_plan" => {
            let args = parse_arguments::<CreateModelRemapPlanArgs>(arguments)?;
            if args.restore_default && args.target_id.is_some() {
                return Err("恢复默认和指定目标不能同时设置。".to_string());
            }
            if !args.restore_default && args.target_id.is_none() {
                return Err("请指定模型目标，或明确选择恢复导入时目标。".to_string());
            }
            let worker_app = app.clone();
            let worker_coordinator = coordinator.clone();
            let target_id = (!args.restore_default).then_some(args.target_id).flatten();
            let plan = tauri::async_runtime::spawn_blocking(move || {
                super::create_model_remap_plan(
                    &worker_app,
                    &worker_coordinator,
                    args.mod_id,
                    args.group_key,
                    target_id,
                )
            })
            .await
            .map_err(|error| format!("模型改绑计划生成任务失败：{error}"))??;
            ToolExecution::plan(plan)
        }
        "search_builtin_docs" => {
            let args = parse_arguments::<SearchBuiltinDocsArgs>(arguments)?;
            let docs = builtin_docs::search_builtin_docs(
                &args.query,
                args.domain.as_deref(),
                args.limit.unwrap_or(5),
            )?;
            let evidence = builtin_docs_evidence(&docs);
            Ok(ToolExecution::knowledge_query(
                serde_json::to_string(&json!({
                    "ok": true,
                    "resultCount": docs.len(),
                    "documents": docs
                }))
                .map_err(|error| format!("无法序列化内置文档查询结果：{error}"))?,
                evidence,
            ))
        }
        "search_mod_sources" => {
            let args = parse_arguments::<SearchModSourcesArgs>(arguments)?;
            let key = super::require_deepseek_api_key()?;
            let model = config::load(app)?.deep_seek_model;
            let results = source_search::search(&key, model, &args.query).await?;
            let mut values = Vec::with_capacity(results.len());
            for result in results {
                values.push(json!({
                    "title": result.title,
                    "url": result.url,
                    "source": result.source,
                    "author": result.author,
                    "summary": result.summary,
                    "sourceKind": result.source_kind,
                    "sourceKindLabel": result.source_kind_label,
                    "accessMode": result.access_mode,
                    "accessModeLabel": result.access_mode_label,
                    "accessNote": result.access_note
                }));
            }
            Ok(ToolExecution::query(
                json!({
                    "ok": true,
                    "resultCount": values.len(),
                    "results": values
                })
                .to_string(),
            ))
        }
        _ => Err("模型请求了未开放的工具。".to_string()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SearchLocalModsArgs {
    query: Option<String>,
    enabled: Option<bool>,
    category: Option<String>,
    offset: Option<usize>,
    limit: Option<usize>,
    #[serde(default)]
    include_details: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetModDetailsArgs {
    mod_ids: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConflictArgs {
    #[serde(default)]
    include_files: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GetRemapOptionsArgs {
    mod_id: String,
    group_key: Option<String>,
    query: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateModActionPlanArgs {
    action: String,
    mod_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateConflictOrderPlanArgs {
    group_id: String,
    ordered_mod_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateModelRemapPlanArgs {
    mod_id: String,
    group_key: String,
    target_id: Option<String>,
    #[serde(default)]
    restore_default: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SearchBuiltinDocsArgs {
    query: String,
    domain: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SearchModSourcesArgs {
    query: String,
}

fn parse_arguments<T: for<'de> Deserialize<'de>>(arguments: &str) -> Result<T, String> {
    serde_json::from_str(arguments).map_err(|error| format!("AI 工具参数格式无效：{error}"))
}

fn builtin_docs_evidence(docs: &[builtin_docs::BuiltinDocMatch]) -> Vec<AgentKnowledgeEvidence> {
    docs.iter()
        .map(|doc| AgentKnowledgeEvidence {
            evidence_id: format!("{}:builtin:{}", doc.pack_id, doc.id),
            title: doc.title.clone(),
            game_version: doc.game_version.clone(),
            confidence: doc.confidence,
            source_title: Some(doc.source_title.clone()),
            source_url: None,
            pack_id: doc.pack_id.clone(),
            pack_version: "builtin".to_string(),
            source_tier: "localReference".to_string(),
        })
        .collect()
}

async fn load_snapshot(app: &AppHandle) -> Result<mod_library::ModWorkspaceSnapshot, String> {
    let worker_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        mod_library::get_mod_workspace_snapshot_with_progress(
            &worker_app,
            &OperationReporter::default(),
        )
    })
    .await
    .map_err(|error| format!("本地 MOD 查询任务失败：{error}"))?
}

fn get_mod_remap_options(app: &AppHandle, args: GetRemapOptionsArgs) -> Result<String, String> {
    let details = mod_library::get_mod_remap_details(app, args.mod_id)?;
    let query = args.query.unwrap_or_default().trim().to_lowercase();
    let limit = args.limit.unwrap_or(30).clamp(1, 30);
    let groups = details
        .groups
        .into_iter()
        .filter(|group| {
            args.group_key
                .as_ref()
                .is_none_or(|group_key| group.group_key == *group_key)
        })
        .map(|group| {
            let matches = group
                .targets
                .iter()
                .filter(|target| {
                    query.is_empty()
                        || target.target_id.to_lowercase().contains(&query)
                        || target.model_id.to_lowercase().contains(&query)
                        || target
                            .game_ids
                            .iter()
                            .chain(target.display_names.iter())
                            .any(|value| value.to_lowercase().contains(&query))
                })
                .collect::<Vec<_>>();
            let total = matches.len();
            let targets = matches
                .into_iter()
                .take(limit)
                .map(|target| {
                    json!({
                        "targetId": target.target_id,
                        "modelId": target.model_id,
                        "gameIds": target.game_ids,
                        "displayNames": target.display_names,
                        "affectedParts": target.affected_parts
                    })
                })
                .collect::<Vec<_>>();
            json!({
                "groupKey": group.group_key,
                "modelKind": group.model_kind,
                "subKind": group.sub_kind,
                "sourceModelIds": group.source_model_ids,
                "sourceDisplayNames": group.source_display_names,
                "selectedTargetId": group.selected_target_id,
                "originalTargetId": group.original_target_id,
                "allowsManualTarget": group.allows_manual_target,
                "targetCount": total,
                "returned": targets.len(),
                "truncated": total > targets.len(),
                "targets": targets
            })
        })
        .collect::<Vec<_>>();
    if groups.is_empty() {
        return Err("没有找到匹配的模型替换分组。".to_string());
    }
    Ok(json!({
        "ok": true,
        "modId": details.mod_id,
        "name": details.name,
        "enabled": details.enabled,
        "groups": groups,
        "warnings": details.warnings
    })
    .to_string())
}

fn search_local_mods(
    snapshot: mod_library::ModWorkspaceSnapshot,
    args: SearchLocalModsArgs,
) -> Result<String, String> {
    let query = args.query.unwrap_or_default().trim().to_lowercase();
    let category = args.category.unwrap_or_default().trim().to_lowercase();
    let limit = normalized_limit(args.limit);
    let matches = snapshot
        .installed_mods
        .mods
        .iter()
        .filter(|item| args.enabled.is_none_or(|enabled| item.enabled == enabled))
        .filter(|item| {
            category.is_empty()
                || item
                    .categories
                    .iter()
                    .any(|value| value.name.to_lowercase().contains(&category))
        })
        .filter(|item| query.is_empty() || mod_search_text(item).contains(&query))
        .collect::<Vec<_>>();
    let total = matches.len();
    let (start, end, next_offset) = pagination_bounds(total, args.offset.unwrap_or(0), limit);
    let mods = matches
        .into_iter()
        .skip(start)
        .take(end - start)
        .map(|item| {
            let mut result = json!({
                "id": item.id,
                "name": item.name,
                "enabled": item.enabled,
                "partiallyOverridden": item.partially_overridden,
                "categories": item.categories.iter().map(|value| value.name.as_str()).collect::<Vec<_>>()
            });
            if args.include_details {
                result["replacements"] =
                    Value::Array(replacement_summaries(&item.model_replacements));
            }
            result
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "ok": true,
        "total": total,
        "offset": start,
        "returned": mods.len(),
        "nextOffset": next_offset,
        "truncated": next_offset.is_some(),
        "mods": mods
    })
    .to_string())
}

fn get_mod_details(
    snapshot: mod_library::ModWorkspaceSnapshot,
    args: GetModDetailsArgs,
) -> Result<String, String> {
    if args.mod_ids.is_empty() || args.mod_ids.len() > 10 {
        return Err("一次只能查询 1 到 10 个 MOD。".to_string());
    }
    let mut mods = Vec::new();
    let mut missing_ids = Vec::new();
    for mod_id in args.mod_ids {
        let Some(item) = snapshot
            .installed_mods
            .mods
            .iter()
            .find(|item| item.id == mod_id)
        else {
            missing_ids.push(mod_id);
            continue;
        };
        let conflicts = snapshot
            .conflict_report
            .groups
            .iter()
            .filter(|group| {
                group
                    .participants
                    .iter()
                    .any(|participant| participant.mod_id == item.id)
            })
            .map(|group| {
                json!({
                    "groupId": group.group_id,
                    "conflictFileCount": group.conflict_file_count,
                    "participants": group.participants.iter().map(|participant| participant.name.as_str()).collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        mods.push(json!({
            "id": item.id,
            "name": item.name,
            "originalName": item.original_name,
            "note": item.note,
            "enabled": item.enabled,
            "partiallyOverridden": item.partially_overridden,
            "categories": item.categories.iter().map(|value| value.name.as_str()).collect::<Vec<_>>(),
            "replacements": replacement_summaries(&item.model_replacements),
            "fileCount": item.file_count,
            "files": item.files.iter().take(MAX_MOD_DETAIL_FILES).map(|file| file.deploy_relative_path.as_str()).collect::<Vec<_>>(),
            "filesTruncated": item.files.len() > MAX_MOD_DETAIL_FILES,
            "conflicts": conflicts
        }));
    }
    Ok(json!({ "ok": true, "mods": mods, "missingIds": missing_ids }).to_string())
}

fn get_enabled_conflicts(
    snapshot: mod_library::ModWorkspaceSnapshot,
    args: ConflictArgs,
) -> Result<String, String> {
    let groups = snapshot
        .conflict_report
        .groups
        .iter()
        .map(|group| {
            json!({
                "groupId": group.group_id,
                "conflictFileCount": group.conflict_file_count,
                "participants": group.participants.iter().map(|participant| json!({
                    "modId": participant.mod_id,
                    "name": participant.name,
                    "enabled": participant.enabled,
                    "priority": participant.order
                })).collect::<Vec<_>>(),
                "conflictFiles": args.include_files.then(|| group.conflict_files.iter().take(50).collect::<Vec<_>>())
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "ok": true,
        "conflictCount": snapshot.conflict_report.conflict_count,
        "groups": groups
    })
    .to_string())
}

fn mod_search_text(item: &mod_library::InstalledModSummary) -> String {
    let mut values = vec![
        item.name.as_str(),
        item.original_name.as_str(),
        item.note.as_str(),
    ];
    values.extend(item.categories.iter().map(|value| value.name.as_str()));
    values.extend(
        item.model_replacements
            .iter()
            .flat_map(|replacement| replacement.display_names.iter().map(String::as_str)),
    );
    values.extend(
        item.model_replacements
            .iter()
            .map(|replacement| replacement.model_id.as_str()),
    );
    values.extend(item.model_replacements.iter().flat_map(|replacement| {
        [
            replacement.model_kind.as_str(),
            replacement.sub_kind.as_str(),
        ]
    }));
    values.join(" ").to_lowercase()
}

fn replacement_summaries(replacements: &[model_recognition::ModelReplacement]) -> Vec<Value> {
    replacements
        .iter()
        .take(20)
        .map(|replacement| {
            json!({
                "kind": replacement.model_kind,
                "subKind": replacement.sub_kind,
                "modelId": replacement.model_id,
                "displayNames": replacement.display_names.iter().take(6).collect::<Vec<_>>()
            })
        })
        .collect()
}

fn normalized_limit(limit: Option<usize>) -> usize {
    limit
        .unwrap_or(DEFAULT_RESULT_LIMIT)
        .clamp(1, MAX_RESULT_LIMIT)
}

/// 将越界 offset 收敛到结果末尾，并明确给出下一页起点。
fn pagination_bounds(total: usize, offset: usize, limit: usize) -> (usize, usize, Option<usize>) {
    let start = offset.min(total);
    let end = start.saturating_add(limit).min(total);
    let next_offset = (end < total).then_some(end);
    (start, end, next_offset)
}

#[cfg(test)]
mod tests {
    use super::{
        normalized_limit, pagination_bounds, tool_definitions, DEFAULT_RESULT_LIMIT,
        MAX_RESULT_LIMIT,
    };

    #[test]
    fn local_mod_results_can_continue_after_the_first_hundred_items() {
        assert_eq!(pagination_bounds(103, 0, 100), (0, 100, Some(100)));
        assert_eq!(pagination_bounds(103, 100, 100), (100, 103, None));
    }

    #[test]
    fn pagination_handles_out_of_range_offsets_and_limits() {
        assert_eq!(pagination_bounds(10, 99, 100), (10, 10, None));
        assert_eq!(normalized_limit(None), DEFAULT_RESULT_LIMIT);
        assert_eq!(normalized_limit(Some(999)), MAX_RESULT_LIMIT);
    }

    #[test]
    fn core_mod_management_tools_are_exposed_to_the_agent() {
        let names = tool_definitions()
            .into_iter()
            .filter_map(|item| item["function"]["name"].as_str().map(str::to_string))
            .collect::<Vec<_>>();

        assert!(names.contains(&"search_local_mods".to_string()));
        assert!(names.contains(&"get_mod_details".to_string()));
        assert!(names.contains(&"create_mod_action_plan".to_string()));
        assert!(names.contains(&"search_builtin_docs".to_string()));
        assert!(names.contains(&"search_mod_sources".to_string()));
        assert!(!names.contains(&"lookup_game_entities".to_string()));
        assert!(!names.contains(&"search_game_sources".to_string()));
    }
}
