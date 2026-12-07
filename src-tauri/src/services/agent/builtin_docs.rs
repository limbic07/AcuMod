use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const ACUMOD_HELP_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../references/knowledge/sources/acumod-help-documents.json"
));
const MODDING_DOCS_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../references/knowledge/sources/modding-documents.json"
));

#[derive(Deserialize)]
struct BuiltinDocBundle {
    documents: Vec<RawBuiltinDoc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBuiltinDoc {
    id: String,
    domain: String,
    title: String,
    body: String,
    #[serde(default = "default_game_version")]
    game_version: String,
    #[serde(default = "default_confidence")]
    confidence: f64,
}

fn default_game_version() -> String {
    "15.23".to_string()
}

fn default_confidence() -> f64 {
    1.0
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BuiltinDocMatch {
    pub id: String,
    pub pack_id: String,
    pub source_title: String,
    pub domain: String,
    pub title: String,
    pub body: String,
    pub game_version: String,
    pub confidence: f64,
}

static BUILTIN_DOCS: OnceLock<Vec<BuiltinDocMatch>> = OnceLock::new();

fn all_docs() -> &'static [BuiltinDocMatch] {
    BUILTIN_DOCS.get_or_init(|| {
        let mut docs = Vec::new();
        for (json, pack_id, source_title) in [
            (ACUMOD_HELP_JSON, "acumod-help", "Acumod 内置使用说明"),
            (MODDING_DOCS_JSON, "mhw-modding", "MHW MOD 内置基础规则"),
        ] {
            if let Ok(bundle) = serde_json::from_str::<BuiltinDocBundle>(json) {
                for doc in bundle.documents {
                    docs.push(BuiltinDocMatch {
                        id: doc.id,
                        pack_id: pack_id.to_string(),
                        source_title: source_title.to_string(),
                        domain: doc.domain,
                        title: doc.title,
                        body: doc.body,
                        game_version: doc.game_version,
                        confidence: doc.confidence,
                    });
                }
            }
        }
        docs
    })
}

/// 在内置的 Acumod 使用说明与 MHW MOD 基础规则中做轻量内存检索，不依赖 SQLite 或外部知识包。
pub(crate) fn search_builtin_docs(
    query: &str,
    domain: Option<&str>,
    limit: usize,
) -> Result<Vec<BuiltinDocMatch>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("内置文档查询关键词不能为空。".to_string());
    }
    let normalized_domain = match domain.map(str::trim).filter(|value| !value.is_empty()) {
        None => None,
        Some("acumod-help") => Some("acumod-help"),
        Some("mhw-modding") => Some("mhw-modding"),
        Some(_) => {
            return Err("不支持的内置文档领域，仅支持 acumod-help 或 mhw-modding。".to_string())
        }
    };
    let limit = limit.clamp(1, 10);
    let query_lower = query.to_lowercase();
    let tokens = query_tokens(&query_lower);

    let mut scored = all_docs()
        .iter()
        .filter(|doc| normalized_domain.is_none_or(|expected| doc.pack_id == expected))
        .filter_map(|doc| {
            let score = score_doc(doc, &query_lower, &tokens);
            (score > 0).then_some((score, doc))
        })
        .collect::<Vec<_>>();

    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.id.cmp(&right.1.id))
    });
    Ok(scored
        .into_iter()
        .take(limit)
        .map(|(_, doc)| doc.clone())
        .collect())
}

fn query_tokens(query_lower: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for part in query_lower.split(|character: char| {
        character.is_whitespace()
            || matches!(character, '/' | '\\' | ',' | '，' | '、' | '？' | '?')
    }) {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        tokens.push(trimmed.to_string());
        // 对纯中文长短语补 2 字滑动切片，保证“怎么导入压缩包”“贴图丢失”等自然问句能命中内置条文。
        let chars = trimmed.chars().collect::<Vec<_>>();
        if chars.len() >= 4 && chars.iter().all(|ch| !ch.is_ascii()) {
            for window in chars.windows(2) {
                tokens.push(window.iter().collect());
            }
        }
    }
    tokens.sort();
    tokens.dedup();
    tokens
}

fn score_doc(doc: &BuiltinDocMatch, query_lower: &str, tokens: &[String]) -> usize {
    let title_lower = doc.title.to_lowercase();
    let body_lower = doc.body.to_lowercase();
    let domain_lower = doc.domain.to_lowercase();
    let mut score = 0;

    if title_lower.contains(query_lower) {
        score += 40;
    }
    if body_lower.contains(query_lower) {
        score += 20;
    }
    for token in tokens {
        if token.chars().count() < 2 {
            continue;
        }
        if title_lower.contains(token.as_str()) {
            score += 10;
        }
        if domain_lower.contains(token.as_str()) {
            score += 6;
        }
        if body_lower.contains(token.as_str()) {
            score += 4;
        }
    }
    score
}

#[cfg(test)]
mod tests {
    use super::search_builtin_docs;

    #[test]
    fn finds_acumod_help_and_modding_docs_from_embedded_json() {
        let help = search_builtin_docs("压缩包 导入", Some("acumod-help"), 5).unwrap();
        assert!(!help.is_empty());
        assert!(help.iter().all(|doc| doc.pack_id == "acumod-help"));

        let modding = search_builtin_docs("MRL3 贴图", Some("mhw-modding"), 5).unwrap();
        assert!(!modding.is_empty());
        assert!(modding.iter().any(|doc| doc.id == "modding-mrl3"));
    }
}
