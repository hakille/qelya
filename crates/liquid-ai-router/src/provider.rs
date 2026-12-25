//! Pluggable external cloud LLM provider interface for optional Tier 3 fallback.

use liquid_core::UserPreferences;
use liquid_primitives::CardSchema;
use serde::{Deserialize, Serialize};

use crate::error::RouterError;

/// Structured request passed to an optional cloud [`ExternalLlmProvider`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalLlmRequest {
    pub prompt: String,
    pub user_preferences: UserPreferences,
    pub available_services: Vec<String>,
    pub card_id: u64,
    pub context_hint: Option<String>,
}

/// Strictly typed card response returned by an [`ExternalLlmProvider`].
///
/// The router ALWAYS validates the returned `card` via `CardValidator::validate` before emitting it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalLlmResponse {
    pub card: CardSchema,
    pub provider_name: String,
    pub model_name: String,
    pub latency_ms: u64,
}

/// Trait allowing optional cloud LLM integration (Gemini / OpenAI / Anthropic) when configured via env vars.
pub trait ExternalLlmProvider: Send + Sync {
    /// Human-readable provider identifier (e.g. `"gemini"`, `"openai"`, `"noop"`).
    fn provider_name(&self) -> &str;

    /// Returns `true` if API credentials are present and the provider is ready for requests.
    fn is_configured(&self) -> bool;

    /// Synthesizes a strictly typed [`CardSchema`] from a telegraphic prompt and user context.
    fn synthesize_card(&self, req: &ExternalLlmRequest) -> Result<ExternalLlmResponse, RouterError>;
}

/// Environment-discovered external LLM configuration (never exposes raw keys in Debug output).
#[derive(Clone, PartialEq, Eq)]
pub struct EnvLlmProviderConfig {
    pub provider_name: String,
    pub model_name: String,
    pub endpoint: String,
    api_key_present: bool,
}

impl std::fmt::Debug for EnvLlmProviderConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvLlmProviderConfig")
            .field("provider_name", &self.provider_name)
            .field("model_name", &self.model_name)
            .field("endpoint", &self.endpoint)
            .field("api_key_present", &self.api_key_present)
            .finish()
    }
}

impl EnvLlmProviderConfig {
    /// Inspects standard environment variables (`LIQUID_LLM_API_KEY`, `GEMINI_API_KEY`, `OPENAI_API_KEY`)
    /// to detect whether an optional cloud LLM provider has been configured.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        if std::env::var("LIQUID_LLM_API_KEY")
            .ok()
            .is_some_and(|v| !v.trim().is_empty())
        {
            return Some(Self {
                provider_name: std::env::var("LIQUID_LLM_PROVIDER")
                    .unwrap_or_else(|_| "liquid-cloud".to_string()),
                model_name: std::env::var("LIQUID_LLM_MODEL")
                    .unwrap_or_else(|_| "gemini-2.5-flash".to_string()),
                endpoint: std::env::var("LIQUID_LLM_ENDPOINT")
                    .unwrap_or_else(|_| "https://generativelanguage.googleapis.com".to_string()),
                api_key_present: true,
            });
        }
        if std::env::var("GEMINI_API_KEY")
            .ok()
            .is_some_and(|v| !v.trim().is_empty())
        {
            return Some(Self {
                provider_name: "gemini".to_string(),
                model_name: "gemini-2.5-flash".to_string(),
                endpoint: "https://generativelanguage.googleapis.com".to_string(),
                api_key_present: true,
            });
        }
        if std::env::var("OPENAI_API_KEY")
            .ok()
            .is_some_and(|v| !v.trim().is_empty())
        {
            return Some(Self {
                provider_name: "openai".to_string(),
                model_name: "gpt-4o-mini".to_string(),
                endpoint: "https://api.openai.com/v1/responses".to_string(),
                api_key_present: true,
            });
        }
        None
    }

    /// Returns `true` if a non-empty API key was detected.
    #[must_use]
    pub fn is_configured(&self) -> bool {
        self.api_key_present
    }
}

/// Default offline-safe no-op provider used when no cloud LLM API key is configured.
#[derive(Debug, Default)]
pub struct NoopExternalLlmProvider;

impl ExternalLlmProvider for NoopExternalLlmProvider {
    fn provider_name(&self) -> &str {
        "offline-local"
    }

    fn is_configured(&self) -> bool {
        false
    }

    fn synthesize_card(&self, _req: &ExternalLlmRequest) -> Result<ExternalLlmResponse, RouterError> {
        Err(RouterError::ExternalProvider(
            "no external LLM API key configured; staying on deterministic local tiers".to_string(),
        ))
    }
}
