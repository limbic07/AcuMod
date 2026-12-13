use std::{
    collections::{BTreeMap, HashSet},
    sync::OnceLock,
    time::{Duration, Instant},
};

use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::storage::config::DeepSeekModel;

use super::{
    tools, AgentConnectionResult, AgentCoordinator, AgentEventSender, AgentKnowledgeEvidence,
};

const DEEPSEEK_CHAT_URL: &str = "https://api.deepseek.com/chat/completions";
const MAX_TOOL_ROUNDS: usize = 24;
const MAX_HISTORY_MESSAGES: usize = 48;
const MAX_PERSISTED_TOOL_CHARS: usize = 1_500;
const MAX_KNOWLEDGE_EVIDENCE: usize = 20;

static DEEPSEEK_HTTP_CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();

const SYSTEM_PROMPT: &str = r#"你是 Acumen MOD Manager 内置助手 AcuAI，面向简体中文的 Monster Hunter: World（MHW）玩家。
你专注于帮助用户管理本地 MOD、排查冲突、改绑模型、解答 Acumod 使用方法与 MOD 基础知识，以及联网搜索 MOD 页面。
1. 涉及用户本地 MOD、冲突、游戏目录或模型改绑状态时，必须先调用工具查询，不得凭空猜测。
2. 只读工具可以直接调用；启用、禁用、卸载、调整冲突优先级和模型改绑只能调用对应的 create_*_plan 工具生成待确认计划，绝不能声称已经执行。
3. 创建计划前必须先用查询工具取得稳定 MOD ID 和当前状态。名称匹配不唯一、目标不完整或用户意图含糊时先追问，禁止自行决定。冲突顺序必须提交组内全部成员，数组越靠前优先级越高。模型改绑必须先禁用 MOD 并查询精确 groupKey 和 targetId；人物语音只支持识别，不能改绑。
4. 用户询问某个已安装 MOD 包含什么文件或改了什么内容时，使用 search_local_mods 和 get_mod_details（附带替换目标与部署文件路径摘要）进行说明。
5. 用户询问 Acumod 软件使用方法（导入、启停、冲突、排序、分支组、改绑等）或 MHW MOD 基础路径/格式规则（nativePC、MOD3、MRL3、TEX、EVAM、plugins 等）时，优先调用 search_builtin_docs 查询内置文档。
6. 用户表达“搜索、寻找、推荐、帮我找”MOD 的意图时，调用 search_mod_sources。候选必须显示来源、来源类型和可点击链接，不得编造链接；提醒用户在浏览器下载后直接拖入 Acumod 窗口导入。哔哩哔哩仅作视频/动态演示来源，不能声称视频本身是可安装文件。
7. 当用户要求“所有”“全部”或完整列表时，必须检查 nextOffset 持续分页直到为 null，再完整列出并说明总数。
8. 用户顺带询问普通 MHW 游戏知识时可直接回答；如涉及精确数值且不确定，请坦诚说明可能存在版本或记忆误差。
9. 回答使用简洁清晰的 Markdown（禁止 HTML 表格），不要输出工具 JSON、内部函数名、准备调用工具的过渡语或推理过程；需要调用工具时直接调用且 content 留空。"#;
const MARKDOWN_TABLE_RULE: &str =
    "表格只能使用 Markdown 输出，禁止输出任何 HTML 表格或 <table> 标签。";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct DeepSeekMessage {
    role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tool_calls: Vec<DeepSeekToolCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

impl DeepSeekMessage {
    fn system(content: impl Into<String>) -> Self {
        Self::plain("system", content)
    }

    fn user(content: impl Into<String>) -> Self {
        Self::plain("user", content)
    }

    fn assistant(content: Option<String>, tool_calls: Vec<DeepSeekToolCall>) -> Self {
        Self {
            role: "assistant".to_string(),
            content,
            tool_calls,
            tool_call_id: None,
        }
    }

    fn tool(tool_call_id: String, content: String) -> Self {
        Self {
            role: "tool".to_string(),
            content: Some(content),
            tool_calls: Vec::new(),
            tool_call_id: Some(tool_call_id),
        }
    }

    fn plain(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.to_string(),
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DeepSeekToolCall {
    id: String,
    #[serde(rename = "type")]
    call_type: String,
    function: DeepSeekFunctionCall,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct DeepSeekFunctionCall {
    name: String,
    arguments: String,
}

#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Default, Deserialize)]
struct StreamDelta {
    content: Option<String>,
    #[serde(default)]
    tool_calls: Vec<StreamToolCallDelta>,
}

#[derive(Deserialize)]
struct StreamToolCallDelta {
    index: usize,
    id: Option<String>,
    function: Option<StreamFunctionDelta>,
}

#[derive(Deserialize)]
struct StreamFunctionDelta {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Default)]
struct ToolCallAccumulator {
    id: String,
    name: String,
    arguments: String,
}

struct StreamOutcome {
    content: String,
    tool_calls: Vec<DeepSeekToolCall>,
}

#[derive(Deserialize)]
struct CompletionResponse {
    #[serde(default)]
    choices: Vec<CompletionChoice>,
}

#[derive(Deserialize)]
struct CompletionChoice {
    message: CompletionMessage,
}

#[derive(Deserialize)]
struct CompletionMessage {
    content: Option<String>,
}

pub(crate) async fn test_connection(
    api_key: &str,
    model: DeepSeekModel,
) -> Result<AgentConnectionResult, String> {
    let client = shared_client()?;
    let started_at = Instant::now();
    let response = client
        .post(DEEPSEEK_CHAT_URL)
        .bearer_auth(api_key)
        .json(&json!({
            "model": model.api_name(),
            "messages": [
                { "role": "system", "content": "你是连接测试助手。" },
                { "role": "user", "content": "只回复：连接正常" }
            ],
            "thinking": { "type": "disabled" },
            "stream": false,
            "max_tokens": 16
        }))
        .send()
        .await
        .map_err(map_request_error)?;
    let response = ensure_success(response).await?;
    let body = response
        .json::<CompletionResponse>()
        .await
        .map_err(|error| format!("无法解析 DeepSeek 连接测试结果：{error}"))?;
    let has_content = body
        .choices
        .first()
        .and_then(|choice| choice.message.content.as_deref())
        .is_some_and(|content| !content.trim().is_empty());
    if !has_content {
        return Err("DeepSeek 已响应，但没有返回可用文本。".to_string());
    }

    Ok(AgentConnectionResult {
        model,
        model_api_name: model.api_name().to_string(),
        elapsed_millis: started_at.elapsed().as_millis(),
        message: "DeepSeek V4 连接正常。".to_string(),
    })
}

pub(crate) async fn run_turn(
    app: &AppHandle,
    coordinator: &AgentCoordinator,
    api_key: &str,
    model: DeepSeekModel,
    mut history: Vec<DeepSeekMessage>,
    user_message: String,
    sender: &mut AgentEventSender,
) -> Result<(Vec<DeepSeekMessage>, String), String> {
    let client = shared_client()?;
    history.push(DeepSeekMessage::user(user_message));
    let mut visible_reply = String::new();
    let mut knowledge_evidence = Vec::new();

    let prefer_english = crate::storage::config::load(app)
        .map(|cfg| cfg.ui_language == crate::storage::config::UiLanguage::En)
        .unwrap_or(false);

    for _ in 0..MAX_TOOL_ROUNDS {
        let mut request_messages = Vec::with_capacity(history.len() + 3);
        request_messages.push(DeepSeekMessage::system(SYSTEM_PROMPT));
        request_messages.push(DeepSeekMessage::system(MARKDOWN_TABLE_RULE));
        if prefer_english {
            request_messages.push(DeepSeekMessage::system(
                "The user's Acumod interface language is set to English. Respond in clear, natural English unless the user explicitly writes in another language, while keeping MOD IDs and file paths exact.",
            ));
        }
        request_messages.extend(history.iter().cloned());

        // 全链路保持流式输出；若本轮最终触发了工具调用，下方会发 textReset 清掉过渡文本。
        let outcome =
            stream_completion(client, api_key, model, &request_messages, sender, true).await?;

        if outcome.tool_calls.is_empty() {
            if outcome.content.trim().is_empty() {
                return Err("DeepSeek 没有返回可显示的回答。".to_string());
            }
            let final_evidence = deduplicate_knowledge_evidence(knowledge_evidence.clone());
            let final_content = outcome.content.trim().to_string();
            visible_reply.push_str(&final_content);
            history.push(DeepSeekMessage::assistant(Some(final_content), Vec::new()));
            sender.emit_knowledge_evidence(final_evidence);
            compact_tool_history(&mut history);
            trim_history(&mut history);
            return Ok((history, visible_reply));
        }

        // 工具轮次的 content 可能是模型误发的准备说明，绝不能混入最终用户回复。
        if !outcome.content.trim().is_empty() {
            sender.emit("textReset", None, None, None);
        }
        history.push(DeepSeekMessage::assistant(
            (!outcome.content.is_empty()).then_some(outcome.content),
            outcome.tool_calls.clone(),
        ));
        for call in outcome.tool_calls {
            let label = tools::tool_label(&call.function.name);
            sender.emit(
                "toolStarted",
                None,
                Some(call.function.name.clone()),
                Some(format!("正在{label}")),
            );
            let tool_result = match tools::execute_tool(
                app,
                coordinator,
                &call.function.name,
                &call.function.arguments,
            )
            .await
            {
                Ok(result) => {
                    sender.emit(
                        "toolFinished",
                        None,
                        Some(call.function.name.clone()),
                        Some(format!("已完成{label}")),
                    );
                    if let Some(plan) = result.plan {
                        sender.emit_plan(plan);
                    }
                    knowledge_evidence.extend(result.knowledge_evidence);
                    result.content
                }
                Err(error) => {
                    sender.emit(
                        "toolFinished",
                        None,
                        Some(call.function.name.clone()),
                        Some(format!("{label}失败，正在整理原因")),
                    );
                    json!({ "ok": false, "error": error }).to_string()
                }
            };
            history.push(DeepSeekMessage::tool(call.id, tool_result));
        }
    }

    Err("AI 工具调用轮次过多，请缩小问题范围后重试。".to_string())
}

fn deduplicate_knowledge_evidence(
    evidence: Vec<AgentKnowledgeEvidence>,
) -> Vec<AgentKnowledgeEvidence> {
    let mut seen = HashSet::new();
    evidence
        .into_iter()
        .filter(|item| seen.insert(item.evidence_id.clone()))
        .take(MAX_KNOWLEDGE_EVIDENCE)
        .collect()
}

async fn stream_completion(
    client: &Client,
    api_key: &str,
    model: DeepSeekModel,
    messages: &[DeepSeekMessage],
    sender: &mut AgentEventSender,
    stream_text: bool,
) -> Result<StreamOutcome, String> {
    let response = client
        .post(DEEPSEEK_CHAT_URL)
        .bearer_auth(api_key)
        .json(&json!({
            "model": model.api_name(),
            "messages": messages,
            "tools": tools::tool_definitions(),
            "tool_choice": "auto",
            "thinking": { "type": "disabled" },
            "stream": true
        }))
        .send()
        .await
        .map_err(map_request_error)?;
    let response = ensure_success(response).await?;
    let mut stream = response.bytes_stream().eventsource();
    let mut content = String::new();
    let mut tool_calls = BTreeMap::<usize, ToolCallAccumulator>::new();

    while let Some(event) = stream.next().await {
        let event = event.map_err(|error| format!("DeepSeek 流式响应中断：{error}"))?;
        if event.data.trim() == "[DONE]" {
            break;
        }
        let chunk = serde_json::from_str::<StreamChunk>(&event.data)
            .map_err(|error| format!("无法解析 DeepSeek 流式响应：{error}"))?;
        for choice in chunk.choices {
            if let Some(delta) = choice.delta.content.filter(|value| !value.is_empty()) {
                content.push_str(&delta);
                if stream_text {
                    sender.emit("textDelta", Some(delta), None, None);
                }
            }
            for delta in choice.delta.tool_calls {
                let accumulated = tool_calls.entry(delta.index).or_default();
                if let Some(id) = delta.id {
                    accumulated.id.push_str(&id);
                }
                if let Some(function) = delta.function {
                    if let Some(name) = function.name {
                        accumulated.name.push_str(&name);
                    }
                    if let Some(arguments) = function.arguments {
                        accumulated.arguments.push_str(&arguments);
                    }
                }
            }
        }
    }

    let tool_calls = tool_calls
        .into_values()
        .map(|call| {
            if call.id.is_empty() || call.name.is_empty() {
                return Err("DeepSeek 返回了不完整的工具调用。".to_string());
            }
            Ok(DeepSeekToolCall {
                id: call.id,
                call_type: "function".to_string(),
                function: DeepSeekFunctionCall {
                    name: call.name,
                    arguments: if call.arguments.trim().is_empty() {
                        "{}".to_string()
                    } else {
                        call.arguments
                    },
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    Ok(StreamOutcome {
        content,
        tool_calls,
    })
}

fn shared_client() -> Result<&'static Client, String> {
    DEEPSEEK_HTTP_CLIENT
        .get_or_init(|| {
            Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(90))
                .user_agent(concat!("Acumen-MOD-Manager/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(|error| format!("无法初始化 DeepSeek 网络客户端：{error}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response, String> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    let body = response.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<Value>(&body).ok().and_then(|value| {
        value
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(Value::as_str)
            .map(sanitize_error_detail)
    });
    let summary = match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => "DeepSeek 访问密钥无效或没有访问权限。",
        StatusCode::PAYMENT_REQUIRED => "DeepSeek 账户余额不足。",
        StatusCode::TOO_MANY_REQUESTS => "DeepSeek 请求过于频繁，请稍后重试。",
        status if status.is_server_error() => "DeepSeek 服务暂时不可用，请稍后重试。",
        _ => "DeepSeek 请求失败。",
    };
    Err(match detail {
        Some(detail) if !detail.is_empty() => format!("{summary} {detail}"),
        _ => summary.to_string(),
    })
}

fn map_request_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        "连接 DeepSeek 超时，请检查网络后重试。".to_string()
    } else if error.is_connect() {
        "无法连接 DeepSeek，请检查网络设置。".to_string()
    } else {
        format!("DeepSeek 网络请求失败：{error}")
    }
}

fn sanitize_error_detail(value: &str) -> String {
    value
        .chars()
        .filter(|character| !character.is_control())
        .take(240)
        .collect::<String>()
}

/// 压缩已结束回合中的超大工具输出，避免后续对话反复上传巨型 JSON 浪费上下文和 Token。
fn compact_tool_history(history: &mut [DeepSeekMessage]) {
    for message in history.iter_mut() {
        if message.role != "tool" {
            continue;
        }
        let Some(content) = message.content.as_mut() else {
            continue;
        };
        if content.chars().count() > MAX_PERSISTED_TOOL_CHARS {
            let truncated = content
                .chars()
                .take(MAX_PERSISTED_TOOL_CHARS)
                .collect::<String>();
            *content = format!("{truncated}…（历史工具输出已精简）");
        }
    }
}

/// 按完整 user 回合裁剪历史，绝不把最后一个 user 回合全部裁空。
fn trim_history(history: &mut Vec<DeepSeekMessage>) {
    // 清理开头的孤立非 user 消息。
    while history
        .first()
        .is_some_and(|message| message.role != "user")
    {
        history.remove(0);
    }

    while history.len() > MAX_HISTORY_MESSAGES {
        let Some(next_user_index) = history
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, message)| message.role == "user")
            .map(|(index, _)| index)
        else {
            // 只剩最后一个完整 user 回合时停止裁剪，避免长工具链直接把记忆清零。
            break;
        };
        history.drain(0..next_user_index);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        deduplicate_knowledge_evidence, trim_history, AgentKnowledgeEvidence, DeepSeekMessage,
        MAX_HISTORY_MESSAGES,
    };

    fn knowledge_evidence(id: &str) -> AgentKnowledgeEvidence {
        AgentKnowledgeEvidence {
            evidence_id: id.to_string(),
            title: "测试知识".to_string(),
            game_version: "15.23".to_string(),
            confidence: 1.0,
            source_title: Some("测试来源".to_string()),
            source_url: None,
            pack_id: "mhwdata".to_string(),
            pack_version: "dev".to_string(),
            source_tier: "localVerified".to_string(),
        }
    }

    #[test]
    fn final_evidence_deduplicates_by_document_id() {
        let evidence = vec![
            knowledge_evidence("acumod-help:builtin:doc-1"),
            knowledge_evidence("acumod-help:builtin:doc-1"),
            knowledge_evidence("acumod-help:builtin:doc-2"),
        ];
        let final_evidence = deduplicate_knowledge_evidence(evidence);

        assert_eq!(final_evidence.len(), 2);
        assert_eq!(final_evidence[0].evidence_id, "acumod-help:builtin:doc-1");
        assert_eq!(final_evidence[1].evidence_id, "acumod-help:builtin:doc-2");
    }

    #[test]
    fn history_trimming_preserves_latest_user_turn_even_with_many_tool_messages() {
        let mut history = vec![DeepSeekMessage::user("latest-question")];
        for index in 0..(MAX_HISTORY_MESSAGES + 5) {
            history.push(DeepSeekMessage::tool(
                format!("call-{index}"),
                "payload".to_string(),
            ));
        }

        trim_history(&mut history);

        assert!(!history.is_empty());
        assert_eq!(
            history.first().map(|message| message.role.as_str()),
            Some("user")
        );
    }

    #[test]
    fn history_trimming_keeps_a_user_message_at_the_boundary() {
        let mut history = vec![DeepSeekMessage::plain("assistant", "orphan")];
        for index in 0..MAX_HISTORY_MESSAGES {
            history.push(DeepSeekMessage::user(format!("user-{index}")));
        }

        trim_history(&mut history);

        assert!(history.len() <= MAX_HISTORY_MESSAGES);
        assert_eq!(
            history.first().map(|message| message.role.as_str()),
            Some("user")
        );
    }
}
