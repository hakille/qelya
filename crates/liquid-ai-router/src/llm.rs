//! Real Optional Multi-Provider LLM Generative UI Driver for Qelya v0.7.0.
//!
//! - Uses `#![forbid(unsafe_code)]` Rustls 0.23 TLS HTTPS transport from `liquid_mcp::http_post_json`
//!   (zero additional heavy crates required).
//! - Reads optional environment variables:
//!   - `GEMINI_API_KEY` (+ optional `QELYA_LLM_MODEL`, `GEMINI_BASE_URL`) → Gemini `generateContent`
//!     with structured JSON output (`responseMimeType: "application/json"`).
//!   - `OPENAI_API_KEY` (+ optional `OPENAI_BASE_URL`, `QELYA_LLM_MODEL`) → OpenAI-compatible
//!     `/chat/completions` with JSON mode.
//! - Strictly skipped inside `#[cfg(test)]` or when `QELYA_OFFLINE=1` / `LIQUID_OFFLINE=1` is set
//!   so tests and offline runs remain 100% deterministic and instant.
//! - Validates and sanitizes LLM JSON output into a strictly checked [`CardSchema`] (whitelisting
//!   safe primitives, clamping string lengths, stripping unsafe fields like payment triggers, and
//!   running `CardValidator::validate`), with instant fallback to the deterministic Qelya engine
//!   on missing key, timeout (5s), or invalid schema.

use std::time::{Duration, Instant};

use liquid_mcp::{http_post_json, is_live_network_enabled};
use liquid_primitives::{
    ActionChip, ActionChipRow, AlertBanner, CardLayer, CardSchema, CardValidator, DataTable,
    FilteredList, FilteredListItem, HeaderStat, KeyFact, KnowledgeCard, KnowledgeSection,
    KnowledgeSource, OptionSelector, PrimitiveNode, SelectableOption, SemanticTone,
};
use serde_json::{json, Value};

use crate::error::RouterError;
use crate::provider::{ExternalLlmProvider, ExternalLlmRequest, ExternalLlmResponse};

/// Hard network deadline for optional cloud LLM calls before falling back to local Qelya tiers.
pub const LLM_HTTP_TIMEOUT: Duration = Duration::from_secs(5);

const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com";
const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_OPENAI_MODEL: &str = "gpt-4o-mini";

const MAX_NODES: usize = 5;
const MAX_TITLE_CHARS: usize = 84;
const MAX_SUBTITLE_CHARS: usize = 140;
const MAX_SUMMARY_CHARS: usize = 560;
const MAX_FIELD_CHARS: usize = 120;
const MAX_LIST_ITEMS: usize = 8;

/// Active LLM engine reported by `GET /api/v1/health`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LlmProviderKind {
    Gemini,
    OpenAi,
    LocalEngine,
}

impl LlmProviderKind {
    /// Canonical string identifier for health & telemetry endpoints.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::LocalEngine => "local_engine",
        }
    }
}

/// Detects the active LLM provider from environment variables (`GEMINI_API_KEY`, `OPENAI_API_KEY`).
///
/// Always reports [`LlmProviderKind::LocalEngine`] inside `#[cfg(test)]` or when `QELYA_OFFLINE=1`
/// so tests and offline runs are deterministic.
#[must_use]
pub fn detect_active_llm_provider() -> LlmProviderKind {
    if !is_live_network_enabled() {
        return LlmProviderKind::LocalEngine;
    }
    if env_non_empty("GEMINI_API_KEY").is_some() {
        return LlmProviderKind::Gemini;
    }
    if env_non_empty("OPENAI_API_KEY").is_some() {
        return LlmProviderKind::OpenAi;
    }
    LlmProviderKind::LocalEngine
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Concrete multi-provider LLM driver supporting Gemini and OpenAI-compatible APIs over Rustls 0.23.
#[derive(Clone)]
pub struct MultiProviderLlmDriver {
    kind: LlmProviderKind,
    api_key: String,
    base_url: String,
    model: String,
    timeout: Duration,
    allow_in_tests: bool,
}

impl std::fmt::Debug for MultiProviderLlmDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MultiProviderLlmDriver")
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("timeout_ms", &self.timeout.as_millis())
            .field("api_key_configured", &(!self.api_key.is_empty()))
            .finish()
    }
}

impl MultiProviderLlmDriver {
    /// Discovers optional Gemini or OpenAI credentials from environment variables.
    ///
    /// Returns `None` if neither key is set, if `QELYA_OFFLINE=1`, or under `#[cfg(test)]`.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        if !is_live_network_enabled() {
            return None;
        }
        if let Some(api_key) = env_non_empty("GEMINI_API_KEY") {
            let model = env_non_empty("QELYA_LLM_MODEL")
                .or_else(|| env_non_empty("LIQUID_LLM_MODEL"))
                .unwrap_or_else(|| DEFAULT_GEMINI_MODEL.to_string());
            let base_url = env_non_empty("GEMINI_BASE_URL")
                .unwrap_or_else(|| DEFAULT_GEMINI_BASE_URL.to_string());
            return Some(Self {
                kind: LlmProviderKind::Gemini,
                api_key,
                base_url,
                model,
                timeout: LLM_HTTP_TIMEOUT,
                allow_in_tests: false,
            });
        }
        if let Some(api_key) = env_non_empty("OPENAI_API_KEY") {
            let model = env_non_empty("QELYA_LLM_MODEL")
                .or_else(|| env_non_empty("LIQUID_LLM_MODEL"))
                .unwrap_or_else(|| DEFAULT_OPENAI_MODEL.to_string());
            let base_url = env_non_empty("OPENAI_BASE_URL")
                .unwrap_or_else(|| DEFAULT_OPENAI_BASE_URL.to_string());
            return Some(Self {
                kind: LlmProviderKind::OpenAi,
                api_key,
                base_url,
                model,
                timeout: LLM_HTTP_TIMEOUT,
                allow_in_tests: false,
            });
        }
        None
    }

    /// Constructs a driver pointed at an explicit endpoint (primarily for deterministic mock tests).
    #[must_use]
    pub fn with_endpoint(
        kind: LlmProviderKind,
        api_key: impl Into<String>,
        base_url: impl Into<String>,
        model: impl Into<String>,
        timeout: Duration,
    ) -> Self {
        Self {
            kind,
            api_key: api_key.into(),
            base_url: base_url.into(),
            model: model.into(),
            timeout,
            allow_in_tests: true,
        }
    }

    /// Returns the active [`LlmProviderKind`].
    #[must_use]
    pub const fn kind(&self) -> LlmProviderKind {
        self.kind
    }

    fn system_prompt() -> &'static str {
        "Tu es Qelya, un moteur d'interface générative en français. Réponds UNIQUEMENT en JSON valide respectant ce schéma:\
         {\"title\":string,\"subtitle\":string,\"tone\":\"action\"|\"finance\"|\"alert\"|\"neutral\",\
         \"nodes\":[{\"type\":\"header_stat\",\"title\":string,\"value\":string,\"unit\":string?,\"delta_badge\":string?}|\
         {\"type\":\"knowledge_card\",\"entity_title\":string,\"category_badge\":string,\"subtitle\":string,\"summary\":string,\
         \"key_facts\":[{\"label\":string,\"value\":string}],\"sections\":[{\"heading\":string,\"body\":string}],\
         \"sources\":[{\"title\":string,\"domain\":string}]}|\
         {\"type\":\"data_table\",\"caption\":string,\"columns\":[string],\"rows\":[[string]]}|\
         {\"type\":\"filtered_list\",\"heading\":string,\"filter_tags\":[string],\"items\":[{\"id\":string,\"title\":string,\"subtitle\":string?,\"price_label\":string?,\"tags\":[string],\"compatible\":bool}]}|\
         {\"type\":\"alert_banner\",\"title\":string,\"message\":string,\"action_label\":string?,\"action_intent\":string?}|\
         {\"type\":\"action_chip_row\",\"chips\":[{\"id\":string,\"label\":string,\"intent_command\":string}]}]}. \
         Ne génère jamais de paiement ni de code HTML."
    }

    fn call_gemini(&self, req: &ExternalLlmRequest) -> Result<Value, RouterError> {
        let base = self.base_url.trim_end_matches('/');
        let url = format!("{base}/v1beta/models/{}:generateContent", self.model);
        let user_prompt = format!(
            "Demande utilisateur : {}\nPréférences : devise {}, ville {}.\nContexte : {}",
            req.prompt,
            req.user_preferences.currency,
            req.user_preferences.home_address,
            req.context_hint.as_deref().unwrap_or("aucun")
        );

        let body = json!({
            "systemInstruction": {
                "parts": [{ "text": Self::system_prompt() }]
            },
            "contents": [{
                "role": "user",
                "parts": [{ "text": user_prompt }]
            }],
            "generationConfig": {
                "temperature": 0.3,
                "maxOutputTokens": 900,
                "responseMimeType": "application/json"
            }
        });

        let raw = http_post_json(
            &url,
            &[("x-goog-api-key", self.api_key.as_str())],
            &body,
            self.timeout,
        )
        .map_err(RouterError::ExternalProvider)?;

        let text = raw
            .pointer("/candidates/0/content/parts/0/text")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RouterError::ExternalProvider("Gemini response missing text candidate".to_string())
            })?;

        parse_llm_json_blob(text)
    }

    fn call_openai(&self, req: &ExternalLlmRequest) -> Result<Value, RouterError> {
        let base = self.base_url.trim_end_matches('/');
        let url = if base.ends_with("/chat/completions") {
            base.to_string()
        } else {
            format!("{base}/chat/completions")
        };

        let user_prompt = format!(
            "Demande utilisateur : {}\nDevise : {}, domicile : {}.",
            req.prompt, req.user_preferences.currency, req.user_preferences.home_address
        );

        let body = json!({
            "model": self.model,
            "temperature": 0.3,
            "max_tokens": 900,
            "response_format": { "type": "json_object" },
            "messages": [
                { "role": "system", "content": Self::system_prompt() },
                { "role": "user", "content": user_prompt }
            ]
        });

        let auth_header = format!("Bearer {}", self.api_key);
        let raw = http_post_json(
            &url,
            &[("Authorization", auth_header.as_str())],
            &body,
            self.timeout,
        )
        .map_err(RouterError::ExternalProvider)?;

        let text = raw
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                RouterError::ExternalProvider("OpenAI response missing message content".to_string())
            })?;

        parse_llm_json_blob(text)
    }
}

impl ExternalLlmProvider for MultiProviderLlmDriver {
    fn provider_name(&self) -> &str {
        self.kind.as_str()
    }

    fn is_configured(&self) -> bool {
        !self.api_key.trim().is_empty()
            && self.kind != LlmProviderKind::LocalEngine
            && (self.allow_in_tests || is_live_network_enabled())
    }

    fn synthesize_card(&self, req: &ExternalLlmRequest) -> Result<ExternalLlmResponse, RouterError> {
        if !self.is_configured() {
            return Err(RouterError::ExternalProvider(
                "LLM provider disabled (offline/test mode or missing API key)".to_string(),
            ));
        }

        let started = Instant::now();
        let structured_json = match self.kind {
            LlmProviderKind::Gemini => self.call_gemini(req)?,
            LlmProviderKind::OpenAi => self.call_openai(req)?,
            LlmProviderKind::LocalEngine => {
                return Err(RouterError::ExternalProvider(
                    "local_engine does not perform outbound LLM calls".to_string(),
                ));
            }
        };

        let card = compile_and_validate_llm_card(&structured_json, req.card_id, &req.prompt)?;
        Ok(ExternalLlmResponse {
            card,
            provider_name: self.kind.as_str().to_string(),
            model_name: self.model.clone(),
            latency_ms: started.elapsed().as_millis() as u64,
        })
    }
}

/// Parses a JSON payload emitted by an LLM, tolerating optional markdown ` ```json ` fences.
pub fn parse_llm_json_blob(raw: &str) -> Result<Value, RouterError> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    };

    serde_json::from_str::<Value>(stripped)
        .map_err(|e| RouterError::ExternalProvider(format!("invalid LLM JSON output: {e}")))
}

/// Validates and sanitizes arbitrary LLM JSON output into a strictly checked [`CardSchema`].
///
/// Security invariants:
/// - Rejects or strips unsafe primitive types (`verified_pay_trigger`, `subscription_guard`,
///   `permission_gate_card`, raw HTML/script payloads).
/// - Clamps all string lengths and collection counts to bounded UI-safe limits.
/// - Runs [`CardValidator::validate`] before returning.
pub fn compile_and_validate_llm_card(
    payload: &Value,
    card_id: u64,
    fallback_prompt: &str,
) -> Result<CardSchema, RouterError> {
    let obj = payload
        .as_object()
        .ok_or_else(|| RouterError::ExternalProvider("LLM JSON root must be an object".into()))?;

    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .map(|s| sanitize_text(s, MAX_TITLE_CHARS))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| sanitize_text(fallback_prompt, MAX_TITLE_CHARS));

    let subtitle = obj
        .get("subtitle")
        .and_then(Value::as_str)
        .map(|s| sanitize_text(s, MAX_SUBTITLE_CHARS))
        .filter(|s| !s.is_empty());

    let tone = parse_tone(obj.get("tone").and_then(Value::as_str));

    let mut nodes = Vec::new();
    if let Some(raw_nodes) = obj.get("nodes").and_then(Value::as_array) {
        for raw_node in raw_nodes.iter().take(MAX_NODES) {
            if let Some(node) = sanitize_llm_node(raw_node, tone) {
                nodes.push(node);
            }
        }
    }

    // If the LLM returned a flat summary object without explicit `nodes`, wrap safely in KnowledgeCard.
    if nodes.is_empty() {
        let summary = obj
            .get("summary")
            .and_then(Value::as_str)
            .map(|s| sanitize_text(s, MAX_SUMMARY_CHARS))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                RouterError::ExternalProvider(
                    "LLM JSON contained zero valid safe UI primitives".to_string(),
                )
            })?;
        nodes.push(PrimitiveNode::KnowledgeCard(KnowledgeCard {
            entity_title: title.clone(),
            category_badge: "Synthèse IA".to_string(),
            subtitle: subtitle
                .clone()
                .unwrap_or_else(|| "Réponse structurée".to_string()),
            summary,
            image_key: None,
            key_facts: Vec::new(),
            sections: Vec::new(),
            sources: Vec::new(),
        }));
    }

    let card = CardSchema {
        card_id,
        title,
        subtitle,
        layer: CardLayer::EphemeralStack,
        master_kind: None,
        tone,
        ttl_seconds: Some(600),
        revision: 1,
        nodes,
    };

    CardValidator::validate(&card)?;
    Ok(card)
}

fn sanitize_llm_node(raw: &Value, default_tone: SemanticTone) -> Option<PrimitiveNode> {
    let obj = raw.as_object()?;
    let node_type = obj
        .get("type")
        .or_else(|| obj.get("kind"))
        .and_then(Value::as_str)?
        .trim()
        .to_ascii_lowercase();

    match node_type.as_str() {
        // Explicitly blocked unsafe / privileged primitives (LLM can NEVER forge payments or gates!)
        "verified_pay_trigger"
        | "verifiedpaytrigger"
        | "subscription_guard"
        | "subscriptionguard"
        | "permission_gate_card"
        | "permissiongatecard" => None,

        "header_stat" | "headerstat" => {
            let title = sanitize_text(obj.get("title").and_then(Value::as_str)?, MAX_FIELD_CHARS);
            let value = sanitize_text(obj.get("value").and_then(Value::as_str)?, 48);
            if title.is_empty() || value.is_empty() {
                return None;
            }
            let unit = obj
                .get("unit")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, 48))
                .filter(|s| !s.is_empty());
            let delta_badge = obj
                .get("delta_badge")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, 64))
                .filter(|s| !s.is_empty());
            let tone = obj
                .get("tone")
                .and_then(Value::as_str)
                .map_or(default_tone, |s| parse_tone(Some(s)));
            Some(PrimitiveNode::HeaderStat(HeaderStat {
                title,
                value,
                unit,
                delta_badge,
                tone,
            }))
        }

        "knowledge_card" | "knowledgecard" => {
            let entity_title = sanitize_text(
                obj.get("entity_title")
                    .or_else(|| obj.get("title"))
                    .and_then(Value::as_str)?,
                MAX_TITLE_CHARS,
            );
            let summary = sanitize_text(obj.get("summary").and_then(Value::as_str)?, MAX_SUMMARY_CHARS);
            if entity_title.is_empty() || summary.is_empty() {
                return None;
            }
            let category_badge = obj
                .get("category_badge")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, 40))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Synthèse".to_string());
            let subtitle = obj
                .get("subtitle")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, MAX_SUBTITLE_CHARS))
                .unwrap_or_default();

            let key_facts = obj
                .get("key_facts")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .take(6)
                        .filter_map(|item| {
                            let label = sanitize_text(item.get("label")?.as_str()?, 40);
                            let value = sanitize_text(item.get("value")?.as_str()?, 80);
                            if label.is_empty() || value.is_empty() {
                                None
                            } else {
                                Some(KeyFact { label, value })
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            let sections = obj
                .get("sections")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .take(4)
                        .filter_map(|item| {
                            let heading = sanitize_text(item.get("heading")?.as_str()?, 64);
                            let body = sanitize_text(item.get("body")?.as_str()?, 420);
                            if heading.is_empty() || body.is_empty() {
                                None
                            } else {
                                Some(KnowledgeSection { heading, body })
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            let sources = obj
                .get("sources")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .take(4)
                        .filter_map(|item| {
                            let title = sanitize_text(item.get("title")?.as_str()?, 64);
                            let domain = sanitize_text(item.get("domain")?.as_str()?, 64);
                            if title.is_empty() || domain.is_empty() {
                                None
                            } else {
                                Some(KnowledgeSource { title, domain })
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            Some(PrimitiveNode::KnowledgeCard(KnowledgeCard {
                entity_title,
                category_badge,
                subtitle,
                summary,
                image_key: None,
                key_facts,
                sections,
                sources,
            }))
        }

        "data_table" | "datatable" => {
            let caption = obj
                .get("caption")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, MAX_FIELD_CHARS))
                .unwrap_or_else(|| "Repères".to_string());
            let columns: Vec<String> = obj
                .get("columns")
                .and_then(Value::as_array)?
                .iter()
                .take(5)
                .filter_map(|c| c.as_str().map(|s| sanitize_text(s, 40)))
                .filter(|s| !s.is_empty())
                .collect();
            if columns.is_empty() {
                return None;
            }
            let col_len = columns.len();
            let rows: Vec<Vec<String>> = obj
                .get("rows")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .take(MAX_LIST_ITEMS)
                        .filter_map(|r| {
                            let cells: Vec<String> = r
                                .as_array()?
                                .iter()
                                .take(col_len)
                                .map(|c| {
                                    c.as_str()
                                        .map(|s| sanitize_text(s, 80))
                                        .unwrap_or_else(|| sanitize_text(&c.to_string(), 80))
                                })
                                .collect();
                            if cells.len() == col_len {
                                Some(cells)
                            } else {
                                None
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(PrimitiveNode::DataTable(DataTable {
                caption,
                columns,
                rows,
                highlight_row: None,
            }))
        }

        "filtered_list" | "filteredlist" => {
            let heading = obj
                .get("heading")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, MAX_FIELD_CHARS))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Éléments".to_string());
            let filter_tags: Vec<String> = obj
                .get("filter_tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .take(5)
                        .filter_map(|v| v.as_str().map(|s| sanitize_text(s, 28)))
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let items: Vec<FilteredListItem> = obj
                .get("items")
                .and_then(Value::as_array)?
                .iter()
                .take(MAX_LIST_ITEMS)
                .enumerate()
                .filter_map(|(idx, item)| {
                    let title = sanitize_text(item.get("title")?.as_str()?, MAX_FIELD_CHARS);
                    if title.is_empty() {
                        return None;
                    }
                    let id = item
                        .get("id")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_id(s, idx))
                        .unwrap_or_else(|| format!("item_{idx}"));
                    let subtitle = item
                        .get("subtitle")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_text(s, MAX_FIELD_CHARS))
                        .filter(|s| !s.is_empty());
                    let price_label = item
                        .get("price_label")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_text(s, 32))
                        .filter(|s| !s.is_empty());
                    let tags = item
                        .get("tags")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .take(4)
                                .filter_map(|v| v.as_str().map(|s| sanitize_text(s, 24)))
                                .filter(|s| !s.is_empty())
                                .collect()
                        })
                        .unwrap_or_default();
                    let compatible = item
                        .get("compatible")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    Some(FilteredListItem {
                        id,
                        title,
                        subtitle,
                        price_label,
                        tags,
                        compatible,
                    })
                })
                .collect();
            if items.is_empty() {
                return None;
            }
            Some(PrimitiveNode::FilteredList(FilteredList {
                heading,
                filter_tags,
                items,
            }))
        }

        "alert_banner" | "alertbanner" => {
            let title = sanitize_text(obj.get("title").and_then(Value::as_str)?, MAX_TITLE_CHARS);
            let message = sanitize_text(obj.get("message").and_then(Value::as_str)?, 300);
            if title.is_empty() || message.is_empty() {
                return None;
            }
            let tone = obj
                .get("tone")
                .and_then(Value::as_str)
                .map_or(default_tone, |s| parse_tone(Some(s)));
            let action_label = obj
                .get("action_label")
                .and_then(Value::as_str)
                .map(|s| sanitize_text(s, 40))
                .filter(|s| !s.is_empty());
            let action_intent = obj
                .get("action_intent")
                .and_then(Value::as_str)
                .map(sanitize_intent_command)
                .filter(|s| !s.is_empty());
            Some(PrimitiveNode::AlertBanner(AlertBanner {
                tone,
                title,
                message,
                action_label,
                action_intent,
            }))
        }

        "action_chip_row" | "actionchiprow" => {
            let chips: Vec<ActionChip> = obj
                .get("chips")
                .and_then(Value::as_array)?
                .iter()
                .take(4)
                .enumerate()
                .filter_map(|(idx, ch)| {
                    let label = sanitize_text(ch.get("label")?.as_str()?, 40);
                    let intent_command = sanitize_intent_command(ch.get("intent_command")?.as_str()?);
                    if label.is_empty() || intent_command.is_empty() {
                        return None;
                    }
                    let id = ch
                        .get("id")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_id(s, idx))
                        .unwrap_or_else(|| format!("llm_chip_{idx}"));
                    let tone = ch
                        .get("tone")
                        .and_then(Value::as_str)
                        .map_or(SemanticTone::Action, |s| parse_tone(Some(s)));
                    Some(ActionChip {
                        id,
                        label,
                        intent_command,
                        tone,
                    })
                })
                .collect();
            if chips.is_empty() {
                return None;
            }
            Some(PrimitiveNode::ActionChipRow(ActionChipRow { chips }))
        }

        "option_selector" | "optionselector" => {
            let prompt = sanitize_text(
                obj.get("prompt").and_then(Value::as_str).unwrap_or("Options"),
                MAX_FIELD_CHARS,
            );
            let options: Vec<SelectableOption> = obj
                .get("options")
                .and_then(Value::as_array)?
                .iter()
                .take(4)
                .enumerate()
                .filter_map(|(idx, opt)| {
                    let title = sanitize_text(opt.get("title")?.as_str()?, MAX_FIELD_CHARS);
                    if title.is_empty() {
                        return None;
                    }
                    let id = format!("llm_opt_{idx}");
                    let subtitle = opt
                        .get("subtitle")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_text(s, MAX_FIELD_CHARS))
                        .filter(|s| !s.is_empty());
                    let badge = opt
                        .get("badge")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_text(s, 36))
                        .filter(|s| !s.is_empty());
                    let metric = opt
                        .get("metric")
                        .and_then(Value::as_str)
                        .map(|s| sanitize_text(s, 32))
                        .filter(|s| !s.is_empty());
                    Some(SelectableOption {
                        id,
                        title,
                        subtitle,
                        badge,
                        metric,
                        price_minor: None,
                        currency: None,
                    })
                })
                .collect();
            if !(2..=4).contains(&options.len()) {
                return None;
            }
            Some(PrimitiveNode::OptionSelector(OptionSelector {
                prompt,
                selected_id: Some(options[0].id.clone()),
                options,
            }))
        }

        _ => None,
    }
}

fn parse_tone(raw: Option<&str>) -> SemanticTone {
    match raw.map(str::to_ascii_lowercase).as_deref() {
        Some("finance") => SemanticTone::Finance,
        Some("alert") => SemanticTone::Alert,
        Some("neutral") => SemanticTone::Neutral,
        _ => SemanticTone::Action,
    }
}

fn sanitize_id(raw: &str, idx: usize) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    if clean.is_empty() {
        format!("id_{idx}")
    } else {
        clean
    }
}

fn sanitize_intent_command(raw: &str) -> String {
    let cleaned = sanitize_text(raw, 96);
    // Block privileged internal command prefixes from untrusted LLM output
    let lower = cleaned.to_ascii_lowercase();
    if lower.starts_with("pay:")
        || lower.starts_with("sub:")
        || lower.starts_with("virtual_card:")
        || lower.contains("javascript:")
    {
        return String::new();
    }
    cleaned
}

fn sanitize_text(raw: &str, max_chars: usize) -> String {
    // Strip control chars and crude HTML tags to guarantee clean UI text
    let mut no_html = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        if ch == '<' {
            in_tag = true;
            continue;
        }
        if ch == '>' {
            in_tag = false;
            continue;
        }
        if !in_tag && (!ch.is_control() || ch == '\n' || ch == ' ') {
            no_html.push(ch);
        }
    }
    let collapsed = no_html.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > max_chars {
        let mut s: String = collapsed.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    } else {
        collapsed
    }
}
