use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Gemini,
    Anthropic,
    OpenAiCompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiCapability {
    Text,
    Vision,
    StructuredOutput,
    ToolUse,
    LongContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiTask {
    TextPlanning,
    ProjectUnderstanding,
    StructuredProjectEdit,
    ToolOrchestration,
    LongDocumentAnalysis,
}

impl AiTask {
    pub fn required_capabilities(self) -> &'static [AiCapability] {
        use AiCapability::*;
        match self {
            Self::TextPlanning => &[Text],
            Self::ProjectUnderstanding => &[Text, Vision],
            Self::StructuredProjectEdit => &[Text, StructuredOutput],
            Self::ToolOrchestration => &[Text, ToolUse, StructuredOutput],
            Self::LongDocumentAnalysis => &[Text, LongContext],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelConfig {
    pub id: String,
    pub enabled: bool,
    pub capabilities: Vec<AiCapability>,
    /// USD micros per one million input tokens. 1 USD = 1,000,000 micros.
    pub input_price_micros_per_million: u64,
    /// USD micros per one million output tokens.
    pub output_price_micros_per_million: u64,
    /// True only when the user has verified the pricing for this exact model.
    pub pricing_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderConfig {
    /// Stable local identifier; never use a secret or API key as an identifier.
    pub id: String,
    pub kind: ProviderKind,
    pub display_name: String,
    /// Required only for OpenAI-compatible endpoints. Must be HTTPS except localhost.
    pub endpoint: Option<String>,
    pub enabled: bool,
    /// Lower numbers have higher priority.
    pub priority: u8,
    /// A provider can only be used as an automatic fallback when this is true.
    pub allow_fallback: bool,
    /// Explicit user consent for paid requests to this provider.
    pub paid_requests_approved: bool,
    /// Optional monthly ceiling in USD micros. None means no configured ceiling.
    pub monthly_budget_micros: Option<u64>,
    /// Usage reported by successful provider responses in the current budget period.
    pub monthly_spend_micros: u64,
    /// Indicates that a secret exists in the OS credential store; the secret itself is never serialized.
    pub credential_configured: bool,
    pub models: Vec<ModelConfig>,
}

impl ProviderConfig {
    pub fn validate(&self) -> Result<(), AiConfigError> {
        if self.id.trim().is_empty() || self.id.len() > 64
            || !self.id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err(AiConfigError::InvalidProviderId);
        }
        if self.display_name.trim().is_empty() || self.display_name.len() > 100 {
            return Err(AiConfigError::InvalidDisplayName);
        }
        if let Some(endpoint) = &self.endpoint {
            if self.kind != ProviderKind::OpenAiCompatible {
                return Err(AiConfigError::UnexpectedEndpoint);
            }
            validate_endpoint(endpoint)?;
        } else if self.kind == ProviderKind::OpenAiCompatible {
            return Err(AiConfigError::EndpointRequired);
        }
        if self.models.is_empty() {
            return Err(AiConfigError::NoModels);
        }
        for model in &self.models {
            if model.id.trim().is_empty() || model.id.len() > 160
                || !model.id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')
            {
                return Err(AiConfigError::InvalidModelId);
            }
            if model.capabilities.is_empty() {
                return Err(AiConfigError::NoModelCapabilities);
            }
        }
        Ok(())
    }
}

fn validate_endpoint(endpoint: &str) -> Result<(), AiConfigError> {
    if endpoint.len() > 2048 || endpoint.contains('?') || endpoint.contains('#')
        || endpoint.chars().any(char::is_control) || endpoint.chars().any(char::is_whitespace)
    {
        return Err(AiConfigError::InvalidEndpoint);
    }
    let lower = endpoint.to_ascii_lowercase();
    let authority = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .and_then(|rest| rest.split(|ch| ch == '/' || ch == '?' || ch == '#').next())
        .filter(|host| !host.is_empty())
        .ok_or(AiConfigError::InvalidEndpoint)?;
    if authority.contains('@') {
        return Err(AiConfigError::EndpointContainsCredentials);
    }
    let is_https = lower.starts_with("https://");
    let is_loopback_http = lower.starts_with("http://")
        && (authority == "localhost" || authority.starts_with("localhost:")
            || authority == "127.0.0.1" || authority.starts_with("127.0.0.1:")
            || authority == "[::1]" || authority.starts_with("[::1]:"));
    if !is_https && !is_loopback_http {
        return Err(AiConfigError::EndpointMustUseHttps);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiProviderStore {
    pub schema_version: u32,
    pub providers: Vec<ProviderConfig>,
}

impl Default for AiProviderStore {
    fn default() -> Self {
        Self { schema_version: 1, providers: Vec::new() }
    }
}

impl AiProviderStore {
    pub fn validate(&self) -> Result<(), AiConfigError> {
        if self.schema_version != 1 {
            return Err(AiConfigError::UnsupportedStoreVersion);
        }
        let mut ids = std::collections::HashSet::new();
        for provider in &self.providers {
            provider.validate()?;
            if !ids.insert(provider.id.to_ascii_lowercase()) {
                return Err(AiConfigError::DuplicateProviderId);
            }
        }
        Ok(())
    }

    pub fn upsert(&mut self, provider: ProviderConfig) -> Result<(), AiConfigError> {
        provider.validate()?;
        if let Some(existing) = self.providers.iter_mut().find(|item| item.id == provider.id) {
            *existing = provider;
        } else {
            self.providers.push(provider);
        }
        self.validate()
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.providers.len();
        self.providers.retain(|provider| provider.id != id);
        before != self.providers.len()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiRouteRequest {
    pub task: AiTask,
    pub input_tokens: u64,
    pub expected_output_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiRouteCandidate {
    pub provider_id: String,
    pub provider_name: String,
    pub model_id: String,
    pub estimated_cost_micros: u64,
    pub is_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiRouteDecision {
    pub selected: AiRouteCandidate,
    pub fallbacks: Vec<AiRouteCandidate>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AiConfigError {
    #[error("Provider ID must be 1–64 characters.")]
    InvalidProviderId,
    #[error("Provider display name must be 1–100 characters.")]
    InvalidDisplayName,
    #[error("OpenAI-compatible provider requires an endpoint.")]
    EndpointRequired,
    #[error("Only OpenAI-compatible providers may define a custom endpoint.")]
    UnexpectedEndpoint,
    #[error("Endpoint must use HTTPS. HTTP is allowed only for localhost.")]
    EndpointMustUseHttps,
    #[error("Endpoint URL is invalid or too long.")]
    InvalidEndpoint,
    #[error("Endpoint must not contain embedded credentials.")]
    EndpointContainsCredentials,
    #[error("Provider must contain at least one model.")]
    NoModels,
    #[error("Model ID must be 1–160 characters.")]
    InvalidModelId,
    #[error("Each model must declare at least one capability.")]
    NoModelCapabilities,
    #[error("Provider IDs must be unique.")]
    DuplicateProviderId,
    #[error("Unsupported provider-store schema version.")]
    UnsupportedStoreVersion,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AiRouteError {
    #[error("No enabled provider has a model compatible with this task.")]
    NoCompatibleModel,
    #[error("The compatible providers are missing saved API credentials.")]
    MissingCredentials,
    #[error("Paid API use has not been explicitly approved for a compatible provider.")]
    PaidApprovalRequired,
    #[error("All compatible providers have reached their configured monthly budget.")]
    BudgetExceeded,
    #[error("Pricing is not configured for a compatible model; verify model pricing before enabling requests.")]
    PricingUnknown,
}

pub fn estimate_cost(model: &ModelConfig, input_tokens: u64, output_tokens: u64) -> u64 {
    fn part(tokens: u64, rate: u64) -> u64 {
        let product = (tokens as u128).saturating_mul(rate as u128);
        ((product + 999_999) / 1_000_000).min(u64::MAX as u128) as u64
    }
    part(input_tokens, model.input_price_micros_per_million)
        .saturating_add(part(output_tokens, model.output_price_micros_per_million))
}

pub fn route_task(
    store: &AiProviderStore,
    request: &AiRouteRequest,
) -> Result<AiRouteDecision, AiRouteError> {
    let required = request.task.required_capabilities();
    let mut compatible = Vec::new();
    let mut any_compatible = false;
    let mut missing_credentials = false;
    let mut paid_approval_missing = false;
    let mut budget_blocked = false;
    let mut pricing_unknown = false;

    for provider in store.providers.iter().filter(|item| item.enabled) {
        for model in provider.models.iter().filter(|item| item.enabled) {
            if !required.iter().all(|cap| model.capabilities.contains(cap)) {
                continue;
            }
            any_compatible = true;
            if !provider.credential_configured {
                missing_credentials = true;
                continue;
            }
            if !model.pricing_configured {
                pricing_unknown = true;
                continue;
            }
            let cost = estimate_cost(model, request.input_tokens, request.expected_output_tokens);
            if cost > 0 && !provider.paid_requests_approved {
                paid_approval_missing = true;
                continue;
            }
            if let Some(limit) = provider.monthly_budget_micros {
                if provider.monthly_spend_micros.saturating_add(cost) > limit {
                    budget_blocked = true;
                    continue;
                }
            }
            compatible.push((provider.priority, AiRouteCandidate {
                provider_id: provider.id.clone(),
                provider_name: provider.display_name.clone(),
                model_id: model.id.clone(),
                estimated_cost_micros: cost,
                is_fallback: false,
            }, provider.allow_fallback));
        }
    }

    compatible.sort_by(|a, b| a.0.cmp(&b.0)
        .then_with(|| a.1.estimated_cost_micros.cmp(&b.1.estimated_cost_micros))
        .then_with(|| a.1.provider_id.cmp(&b.1.provider_id)));

    let Some((_, mut selected, _)) = compatible.first().cloned() else {
        if !any_compatible { return Err(AiRouteError::NoCompatibleModel); }
        if missing_credentials && !paid_approval_missing && !budget_blocked {
            return Err(AiRouteError::MissingCredentials);
        }
        if pricing_unknown && !budget_blocked && !paid_approval_missing {
            return Err(AiRouteError::PricingUnknown);
        }
        if paid_approval_missing && !budget_blocked {
            return Err(AiRouteError::PaidApprovalRequired);
        }
        if budget_blocked { return Err(AiRouteError::BudgetExceeded); }
        if missing_credentials { return Err(AiRouteError::MissingCredentials); }
        return Err(AiRouteError::NoCompatibleModel);
    };

    selected.is_fallback = false;
    let mut fallbacks = Vec::new();
    for (_, mut candidate, allow_fallback) in compatible.into_iter().skip(1) {
        if allow_fallback {
            candidate.is_fallback = true;
            fallbacks.push(candidate);
        }
    }
    Ok(AiRouteDecision { selected, fallbacks })
}


#[derive(Debug, Clone, PartialEq)]
pub struct ProviderHttpRequest {
    pub url: String,
    /// Contains authentication headers. Never log or serialize this structure.
    pub headers: Vec<(String, String)>,
    pub body: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedProviderResponse {
    pub text: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProviderProtocolError {
    #[error("Provider or model is disabled or not configured.")]
    ProviderNotReady,
    #[error("The API key is missing or contains invalid characters.")]
    InvalidCredential,
    #[error("Prompt must contain 1–1,000,000 characters.")]
    InvalidPrompt,
    #[error("The requested model is not registered for this provider.")]
    UnknownModel,
    #[error("The provider response is invalid or does not contain generated text.")]
    InvalidResponse,
    #[error("The provider request failed due to a network or timeout error.")]
    Network,
    #[error("The provider returned HTTP status {0}.")]
    HttpStatus(u16),
    #[error("The provider response exceeded the 4 MiB safety limit.")]
    ResponseTooLarge,
    #[error("The provider response reported an error: {0}")]
    ProviderRejected(String),
}

pub fn build_provider_http_request(
    provider: &ProviderConfig,
    model_id: &str,
    prompt: &str,
    api_key: &str,
) -> Result<ProviderHttpRequest, ProviderProtocolError> {
    if provider.validate().is_err() || !provider.enabled || !provider.credential_configured {
        return Err(ProviderProtocolError::ProviderNotReady);
    }
    if prompt.trim().is_empty() || prompt.chars().count() > 1_000_000 {
        return Err(ProviderProtocolError::InvalidPrompt);
    }
    if api_key.trim().is_empty() || api_key.len() > 8192 || api_key.chars().any(char::is_control) {
        return Err(ProviderProtocolError::InvalidCredential);
    }
    let model = provider.models.iter().find(|item| item.id == model_id && item.enabled)
        .ok_or(ProviderProtocolError::UnknownModel)?;
    if !model.pricing_configured || (model.input_price_micros_per_million > 0 || model.output_price_micros_per_million > 0) && !provider.paid_requests_approved {
        return Err(ProviderProtocolError::ProviderNotReady);
    }

    use serde_json::json;
    let key = api_key.trim().to_string();
    let (url, headers, body) = match provider.kind {
        ProviderKind::Gemini => (
            format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", model.id),
            vec![
                ("content-type".into(), "application/json".into()),
                ("x-goog-api-key".into(), key),
            ],
            json!({
                "contents": [{"role": "user", "parts": [{"text": prompt}]}],
                "generationConfig": {"responseMimeType": "text/plain", "maxOutputTokens": 2048}
            }),
        ),
        ProviderKind::Anthropic => (
            "https://api.anthropic.com/v1/messages".into(),
            vec![
                ("content-type".into(), "application/json".into()),
                ("x-api-key".into(), key),
                ("anthropic-version".into(), "2023-06-01".into()),
            ],
            json!({
                "model": model.id,
                "max_tokens": 2048,
                "messages": [{"role": "user", "content": prompt}]
            }),
        ),
        ProviderKind::OpenAiCompatible => {
            let base = provider.endpoint.as_deref().ok_or(ProviderProtocolError::ProviderNotReady)?;
            (
                format!("{}/chat/completions", base.trim_end_matches('/')),
                vec![
                    ("content-type".into(), "application/json".into()),
                    ("authorization".into(), format!("Bearer {key}")),
                ],
                json!({
                    "model": model.id,
                    "messages": [{"role": "user", "content": prompt}],
                    "max_tokens": 2048
                }),
            )
        }
    };
    Ok(ProviderHttpRequest { url, headers, body })
}

/// Sends one non-streaming provider request. Redirects are disabled to prevent
/// credentials from being forwarded to a different host. Response bodies are
/// bounded before JSON parsing; raw response bodies are never included in errors.
pub async fn execute_provider_request(
    provider: &ProviderConfig,
    model_id: &str,
    prompt: &str,
    api_key: &str,
) -> Result<NormalizedProviderResponse, ProviderProtocolError> {
    const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
    let request = build_provider_http_request(provider, model_id, prompt, api_key)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .connect_timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| ProviderProtocolError::Network)?;

    let mut builder = client.post(&request.url).json(&request.body);
    for (name, value) in &request.headers {
        let name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| ProviderProtocolError::InvalidCredential)?;
        let value = reqwest::header::HeaderValue::from_str(value)
            .map_err(|_| ProviderProtocolError::InvalidCredential)?;
        builder = builder.header(name, value);
    }
    let mut response = builder.send().await.map_err(|_| ProviderProtocolError::Network)?;
    let status = response.status();
    if !status.is_success() {
        return Err(ProviderProtocolError::HttpStatus(status.as_u16()));
    }
    if response.content_length().is_some_and(|length| length > MAX_RESPONSE_BYTES as u64) {
        return Err(ProviderProtocolError::ResponseTooLarge);
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| ProviderProtocolError::Network)? {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(ProviderProtocolError::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|_| ProviderProtocolError::InvalidResponse)?;
    parse_provider_response(provider.kind, &body)
}

pub fn parse_provider_response(
    kind: ProviderKind,
    body: &serde_json::Value,
) -> Result<NormalizedProviderResponse, ProviderProtocolError> {
    if let Some(message) = body.get("error").and_then(|value| value.get("message")).and_then(|value| value.as_str()) {
        return Err(ProviderProtocolError::ProviderRejected(message.chars().take(500).collect()));
    }
    let (text, input_tokens, output_tokens) = match kind {
        ProviderKind::Gemini => (
            body.get("candidates").and_then(|value| value.get(0))
                .and_then(|value| value.get("content")).and_then(|value| value.get("parts"))
                .and_then(|value| value.get(0)).and_then(|value| value.get("text"))
                .and_then(|value| value.as_str()),
            body.get("usageMetadata").and_then(|value| value.get("promptTokenCount")).and_then(|value| value.as_u64()),
            body.get("usageMetadata").and_then(|value| value.get("candidatesTokenCount")).and_then(|value| value.as_u64()),
        ),
        ProviderKind::Anthropic => (
            body.get("content").and_then(|value| value.get(0))
                .and_then(|value| value.get("text")).and_then(|value| value.as_str()),
            body.get("usage").and_then(|value| value.get("input_tokens")).and_then(|value| value.as_u64()),
            body.get("usage").and_then(|value| value.get("output_tokens")).and_then(|value| value.as_u64()),
        ),
        ProviderKind::OpenAiCompatible => (
            body.get("choices").and_then(|value| value.get(0))
                .and_then(|value| value.get("message")).and_then(|value| value.get("content"))
                .and_then(|value| value.as_str()),
            body.get("usage").and_then(|value| value.get("prompt_tokens")).and_then(|value| value.as_u64()),
            body.get("usage").and_then(|value| value.get("completion_tokens")).and_then(|value| value.as_u64()),
        ),
    };
    let text = text.filter(|value| !value.trim().is_empty())
        .ok_or(ProviderProtocolError::InvalidResponse)?;
    Ok(NormalizedProviderResponse {
        text: text.to_string(),
        input_tokens,
        output_tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, capabilities: Vec<AiCapability>, input: u64, output: u64) -> ModelConfig {
        ModelConfig {
            id: id.into(), enabled: true, capabilities,
            input_price_micros_per_million: input,
            output_price_micros_per_million: output, pricing_configured: true,
        }
    }

    fn provider(id: &str, priority: u8, model: ModelConfig) -> ProviderConfig {
        ProviderConfig {
            id: id.into(), kind: ProviderKind::Gemini, display_name: id.into(),
            endpoint: None, enabled: true, priority, allow_fallback: true,
            paid_requests_approved: true, monthly_budget_micros: Some(1_000_000),
            monthly_spend_micros: 0, credential_configured: true, models: vec![model],
        }
    }

    #[test]
    fn routes_to_highest_priority_compatible_provider() {
        let mut store = AiProviderStore::default();
        store.providers.push(provider("second", 2, model("vision", vec![AiCapability::Text, AiCapability::Vision], 0, 0)));
        store.providers.push(provider("first", 1, model("vision", vec![AiCapability::Text, AiCapability::Vision], 0, 0)));
        let route = route_task(&store, &AiRouteRequest { task: AiTask::ProjectUnderstanding, input_tokens: 100, expected_output_tokens: 50 }).unwrap();
        assert_eq!(route.selected.provider_id, "first");
        assert_eq!(route.fallbacks.len(), 1);
        assert_eq!(route.fallbacks[0].provider_id, "second");
    }

    #[test]
    fn refuses_paid_request_without_explicit_approval() {
        let mut item = provider("provider", 1, model("text", vec![AiCapability::Text], 1_000_000, 2_000_000));
        item.paid_requests_approved = false;
        let store = AiProviderStore { schema_version: 1, providers: vec![item] };
        let error = route_task(&store, &AiRouteRequest { task: AiTask::TextPlanning, input_tokens: 10, expected_output_tokens: 10 }).unwrap_err();
        assert_eq!(error, AiRouteError::PaidApprovalRequired);
    }

    #[test]
    fn blocks_route_when_model_pricing_has_not_been_verified() {
        let mut item = provider("provider", 1, model("text", vec![AiCapability::Text], 0, 0));
        item.models[0].pricing_configured = false;
        let store = AiProviderStore { schema_version: 1, providers: vec![item] };
        assert_eq!(
            route_task(&store, &AiRouteRequest { task: AiTask::TextPlanning, input_tokens: 10, expected_output_tokens: 10 }).unwrap_err(),
            AiRouteError::PricingUnknown
        );
    }

    #[test]
    fn refuses_requests_without_saved_credentials() {
        let mut item = provider("provider", 1, model("text", vec![AiCapability::Text], 0, 0));
        item.credential_configured = false;
        let store = AiProviderStore { schema_version: 1, providers: vec![item] };
        assert_eq!(route_task(&store, &AiRouteRequest { task: AiTask::TextPlanning, input_tokens: 1, expected_output_tokens: 1 }).unwrap_err(), AiRouteError::MissingCredentials);
    }

    #[test]
    fn blocks_route_that_would_exceed_monthly_budget() {
        let mut item = provider("provider", 1, model("text", vec![AiCapability::Text], 1_000_000, 0));
        item.monthly_budget_micros = Some(100);
        item.monthly_spend_micros = 95;
        let store = AiProviderStore { schema_version: 1, providers: vec![item] };
        assert_eq!(route_task(&store, &AiRouteRequest { task: AiTask::TextPlanning, input_tokens: 10, expected_output_tokens: 0 }).unwrap_err(), AiRouteError::BudgetExceeded);
    }

    #[test]
    fn endpoint_must_be_https_except_loopback() {
        assert!(validate_endpoint("https://api.example.com/v1").is_ok());
        assert!(validate_endpoint("http://localhost:8080/v1").is_ok());
        assert_eq!(validate_endpoint("http://example.com").unwrap_err(), AiConfigError::EndpointMustUseHttps);
        assert_eq!(validate_endpoint("http://localhost.evil.example").unwrap_err(), AiConfigError::EndpointMustUseHttps);
        assert_eq!(validate_endpoint("https://").unwrap_err(), AiConfigError::InvalidEndpoint);
        assert_eq!(validate_endpoint("https://user:pass@example.com").unwrap_err(), AiConfigError::EndpointContainsCredentials);
    }

    #[test]
    fn provider_store_rejects_duplicate_ids_case_insensitively() {
        let first = provider("Gemini", 1, model("m1", vec![AiCapability::Text], 0, 0));
        let second = provider("gemini", 2, model("m2", vec![AiCapability::Text], 0, 0));
        let store = AiProviderStore { schema_version: 1, providers: vec![first, second] };
        assert_eq!(store.validate().unwrap_err(), AiConfigError::DuplicateProviderId);
    }


    #[test]
    fn builds_gemini_request_with_key_in_header_not_url() {
        let item = provider("gemini", 1, model("gemini-test", vec![AiCapability::Text], 0, 0));
        let request = build_provider_http_request(&item, "gemini-test", "Make a title animation", "secret-token").unwrap();
        assert!(request.url.starts_with("https://generativelanguage.googleapis.com/"));
        assert!(!request.url.contains("secret-token"));
        assert!(request.headers.iter().any(|(name, value)| name == "x-goog-api-key" && value == "secret-token"));
        assert_eq!(request.body["contents"][0]["parts"][0]["text"], "Make a title animation");
        assert_eq!(request.body["generationConfig"]["maxOutputTokens"], 2048);
    }

    #[test]
    fn builds_anthropic_and_openai_compatible_requests() {
        let mut anthropic = provider("claude", 1, model("claude-model", vec![AiCapability::Text], 0, 0));
        anthropic.kind = ProviderKind::Anthropic;
        let request = build_provider_http_request(&anthropic, "claude-model", "Hello", "key").unwrap();
        assert_eq!(request.url, "https://api.anthropic.com/v1/messages");
        assert_eq!(request.body["max_tokens"], 2048);
        assert!(request.headers.iter().any(|(name, value)| name == "anthropic-version" && value == "2023-06-01"));

        let mut compatible = provider("custom", 1, model("custom-model", vec![AiCapability::Text], 0, 0));
        compatible.kind = ProviderKind::OpenAiCompatible;
        compatible.endpoint = Some("https://example.test/v1".into());
        let request = build_provider_http_request(&compatible, "custom-model", "Hello", "key").unwrap();
        assert_eq!(request.url, "https://example.test/v1/chat/completions");
        assert_eq!(request.body["max_tokens"], 2048);
        assert!(request.headers.iter().any(|(name, value)| name == "authorization" && value == "Bearer key"));
    }

    #[test]
    fn normalizes_provider_usage_metadata() {
        let response = parse_provider_response(ProviderKind::Gemini, &serde_json::json!({
            "candidates": [{"content": {"parts": [{"text": "Hello from model"}]}}],
            "usageMetadata": {"promptTokenCount": 12, "candidatesTokenCount": 7}
        })).unwrap();
        assert_eq!(response.text, "Hello from model");
        assert_eq!(response.input_tokens, Some(12));
        assert_eq!(response.output_tokens, Some(7));
    }

    #[test]
    fn normalizes_anthropic_and_openai_compatible_responses() {
        let anthropic = parse_provider_response(ProviderKind::Anthropic, &serde_json::json!({
            "content": [{"type": "text", "text": "Claude result"}],
            "usage": {"input_tokens": 21, "output_tokens": 9}
        })).unwrap();
        assert_eq!(anthropic.text, "Claude result");
        assert_eq!(anthropic.input_tokens, Some(21));
        assert_eq!(anthropic.output_tokens, Some(9));

        let openai = parse_provider_response(ProviderKind::OpenAiCompatible, &serde_json::json!({
            "choices": [{"message": {"role": "assistant", "content": "Compatible result"}}],
            "usage": {"prompt_tokens": 31, "completion_tokens": 11}
        })).unwrap();
        assert_eq!(openai.text, "Compatible result");
        assert_eq!(openai.input_tokens, Some(31));
        assert_eq!(openai.output_tokens, Some(11));
    }

    #[test]
    fn rejects_empty_and_provider_error_responses_without_exposing_raw_payloads() {
        assert_eq!(
            parse_provider_response(ProviderKind::Gemini, &serde_json::json!({"candidates": []})).unwrap_err(),
            ProviderProtocolError::InvalidResponse
        );
        assert_eq!(
            parse_provider_response(ProviderKind::Anthropic, &serde_json::json!({
                "error": {"message": "request rejected"}
            })).unwrap_err(),
            ProviderProtocolError::ProviderRejected("request rejected".into())
        );
    }

    #[test]
    fn secrets_are_not_part_of_provider_serialization() {
        let config = provider("gemini", 1, model("model", vec![AiCapability::Text], 0, 0));
        let json = serde_json::to_string(&config).unwrap();
        assert!(!json.to_ascii_lowercase().contains("api_key"));
        assert!(!json.contains("secret"));
    }
}
