use super::target::blocked_url;
use super::types::{AnthropicThinking, ChatTemplateKwargs, LlmError, ThinkingExtras};
use serde::{Deserialize, Serialize};
use serde_json::json;

const DEFAULT_BASE: &str = "https://api.openai.com/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LlmProviderKind {
    Local,
    Openai,
    Anthropic,
    Google,
    Ollama,
    Lemonade,
    Llamacpp,
    #[default]
    #[serde(other)]
    Custom,
}

/// Where the active endpoint came from. Env still wins on boot; the UI shows this so a
/// restart that re-applies `KLAR_LLM_*` is not a silent overwrite of a saved file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LlmConfigSource {
    #[default]
    File,
    Env,
}

impl LlmConfigSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Env => "env",
        }
    }
}

#[derive(Clone)]
pub struct LlmEndpoint {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub enable_thinking: bool,
    pub provider: LlmProviderKind,
    pub source: LlmConfigSource,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LlmPublic {
    pub configured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub enable_thinking: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// `"env"` or `"file"` when configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl std::fmt::Debug for LlmEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlmEndpoint")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("provider", &self.provider)
            .field("enable_thinking", &self.enable_thinking)
            .field("source", &self.source)
            .field("api_key", &if self.api_key.is_empty() { "" } else { "***" })
            .finish()
    }
}

impl LlmEndpoint {
    pub fn from_env() -> Option<Self> {
        let model = std::env::var("KLAR_LLM_MODEL").ok()?.trim().to_string();
        if model.is_empty() {
            return None;
        }
        Self::from_parts(
            std::env::var("KLAR_LLM_BASE_URL").ok().as_deref().unwrap_or(DEFAULT_BASE),
            std::env::var("KLAR_LLM_API_KEY").ok().as_deref().unwrap_or(""),
            &model,
        )
        .ok()
        .map(|endpoint| endpoint.with_thinking(env_thinking()))
    }

    pub fn from_parts(base_url: &str, api_key: &str, model: &str) -> Result<Self, LlmError> {
        let model = model.trim();
        if model.is_empty() || model.len() > 128 || model.chars().any(char::is_control) {
            return Err(LlmError::InvalidEndpoint("model"));
        }
        let base_url = normalize_base(base_url)?;
        let provider = LlmProviderKind::from_url(&base_url);
        Ok(Self {
            base_url,
            api_key: sanitize_key(api_key)?,
            model: model.to_string(),
            enable_thinking: false,
            provider,
            source: LlmConfigSource::File,
        })
    }

    pub fn with_thinking(mut self, enable_thinking: bool) -> Self {
        self.enable_thinking = enable_thinking;
        self
    }

    pub fn with_provider(mut self, provider: LlmProviderKind) -> Self {
        self.provider = provider;
        self
    }

    pub fn with_source(mut self, source: LlmConfigSource) -> Self {
        self.source = source;
        self
    }

    /// List models without persisting a chat model. Never used by `nlu::parse`.
    pub fn for_discovery(base_url: &str, api_key: &str) -> Result<Self, LlmError> {
        let base_url = normalize_base(base_url)?;
        let provider = LlmProviderKind::from_url(&base_url);
        Ok(Self {
            base_url,
            api_key: sanitize_key(api_key)?,
            model: String::new(),
            enable_thinking: false,
            provider,
            source: LlmConfigSource::File,
        })
    }

    /// Whether `raw` names the address this endpoint is stored for: same scheme, host, port
    /// and path. The stored key goes nowhere else.
    pub fn same_base(&self, raw: &str) -> bool {
        let parts = |base: &str| {
            let url = url::Url::parse(base).ok()?;
            Some((url.scheme().to_string(), url.host_str()?.to_ascii_lowercase(), url.port_or_known_default(), url.path().to_string()))
        };
        match (parts(&self.base_url), normalize_base(raw).ok().and_then(|base| parts(&base))) {
            (Some(stored), Some(asked)) => stored == asked,
            _ => false,
        }
    }

    pub fn is_native_local(&self) -> bool {
        self.provider == LlmProviderKind::Local || self.base_url.starts_with("local://")
    }

    pub fn chat_url(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    pub fn models_url(&self) -> String {
        format!("{}/models", self.base_url)
    }

    /// True when the configured LLM endpoint stays on this machine or private LAN (never leaves the home).
    pub fn is_local(&self) -> bool {
        if self.is_native_local() {
            return true;
        }
        let Ok(url) = url::Url::parse(&self.base_url) else {
            return false;
        };
        let Some(host) = url.host_str() else {
            return false;
        };
        let host_clean = host.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
        if let Ok(ip) = host_clean.parse::<std::net::IpAddr>() {
            return match ip {
                std::net::IpAddr::V4(v4) => {
                    let o = v4.octets();
                    v4.is_loopback() || v4.is_private() || v4.is_link_local() || (o[0] == 100 && (o[1] & 0b1100_0000) == 64)
                }
                std::net::IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
            };
        }
        host_clean == "localhost"
            || host_clean.ends_with(".local")
            || host_clean.ends_with(".lan")
            || host_clean.ends_with(".home")
            || host_clean.ends_with(".internal")
            || host_clean.ends_with(".home.arpa")
            || !host_clean.contains('.')
    }

    /// Gemma / Qwen / llama.cpp need `chat_template_kwargs`. Cloud APIs reject that field.
    pub fn thinking_extras(&self) -> ThinkingExtras {
        let kind = match self.provider {
            LlmProviderKind::Custom => LlmProviderKind::from_url(&self.base_url),
            other => other,
        };
        match kind {
            LlmProviderKind::Local => local_template_thinking(self.enable_thinking),
            LlmProviderKind::Openai => openai_thinking(self.enable_thinking, &self.model),
            LlmProviderKind::Anthropic => anthropic_thinking(self.enable_thinking),
            LlmProviderKind::Google => google_thinking(self.enable_thinking),
            LlmProviderKind::Ollama => ollama_thinking(self.enable_thinking),
            LlmProviderKind::Lemonade | LlmProviderKind::Llamacpp | LlmProviderKind::Custom => {
                if self.base_url.contains(":11434") {
                    ollama_thinking(self.enable_thinking)
                } else {
                    local_template_thinking(self.enable_thinking)
                }
            }
        }
    }

    pub fn chat_template_kwargs(&self) -> Option<ChatTemplateKwargs> {
        self.thinking_extras().chat_template_kwargs
    }

    pub fn public(&self) -> LlmPublic {
        LlmPublic {
            configured: true,
            base_url: Some(self.base_url.clone()),
            model: Some(self.model.clone()),
            enable_thinking: self.enable_thinking,
            provider: Some(self.provider.as_str().to_string()),
            source: Some(self.source.as_str().to_string()),
        }
    }
}

impl LlmProviderKind {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" | "klar_rust" | "builtin" | "native" => Self::Local,
            "openai" => Self::Openai,
            "anthropic" => Self::Anthropic,
            "google" => Self::Google,
            "ollama" => Self::Ollama,
            "lemonade" => Self::Lemonade,
            "llamacpp" => Self::Llamacpp,
            _ => Self::Custom,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Google => "google",
            Self::Ollama => "ollama",
            Self::Lemonade => "lemonade",
            Self::Llamacpp => "llamacpp",
            Self::Custom => "custom",
        }
    }

    pub fn from_url(url: &str) -> Self {
        let raw = url.trim().trim_end_matches('/').to_ascii_lowercase();
        if raw.starts_with("local://") {
            Self::Local
        } else if raw.contains("anthropic.com") {
            Self::Anthropic
        } else if raw.contains("api.openai.com") {
            Self::Openai
        } else if raw.contains("googleapis.com") || raw.contains("generativelanguage") {
            Self::Google
        } else if raw.contains("lemonade")
            || raw.contains(":13305")
            || raw.contains("/api/v1")
            || (raw.contains(":8000") && raw.ends_with("/v1"))
        {
            Self::Lemonade
        } else if raw.contains(":8080") && raw.ends_with("/v1") {
            Self::Llamacpp
        } else {
            Self::Custom
        }
    }
}

impl LlmPublic {
    pub fn empty() -> Self {
        Self { configured: false, base_url: None, model: None, enable_thinking: false, provider: None, source: None }
    }
}

fn local_template_thinking(enable: bool) -> ThinkingExtras {
    ThinkingExtras { chat_template_kwargs: (!enable).then_some(ChatTemplateKwargs { enable_thinking: false }), ..ThinkingExtras::default() }
}

fn ollama_thinking(enable: bool) -> ThinkingExtras {
    ThinkingExtras {
        chat_template_kwargs: (!enable).then_some(ChatTemplateKwargs { enable_thinking: false }),
        think: (!enable).then_some(false),
        ..ThinkingExtras::default()
    }
}

fn openai_reasoning_model(model: &str) -> bool {
    let raw = model.to_ascii_lowercase();
    raw.contains("o1") || raw.contains("o3") || raw.contains("o4") || raw.contains("gpt-5") || raw.contains("reasoning")
}

fn openai_thinking(enable: bool, model: &str) -> ThinkingExtras {
    if !openai_reasoning_model(model) {
        return ThinkingExtras::default();
    }
    ThinkingExtras { reasoning_effort: Some(if enable { "medium" } else { "none" }), ..ThinkingExtras::default() }
}

fn anthropic_thinking(enable: bool) -> ThinkingExtras {
    if enable {
        ThinkingExtras {
            thinking: Some(AnthropicThinking { kind: "enabled".into(), budget_tokens: Some(4096) }),
            ..ThinkingExtras::default()
        }
    } else {
        ThinkingExtras::default()
    }
}

fn google_thinking(enable: bool) -> ThinkingExtras {
    if enable {
        ThinkingExtras { reasoning_effort: Some("medium"), ..ThinkingExtras::default() }
    } else {
        ThinkingExtras {
            reasoning_effort: Some("none"),
            extra_body: Some(json!({ "google": { "thinking_config": { "thinking_budget": 0 } } })),
            ..ThinkingExtras::default()
        }
    }
}

fn env_thinking() -> bool {
    matches!(std::env::var("KLAR_LLM_ENABLE_THINKING").ok().as_deref().map(str::trim), Some("1" | "true" | "TRUE" | "yes" | "on"))
}

fn sanitize_key(api_key: &str) -> Result<String, LlmError> {
    if api_key.len() > 512 || api_key.chars().any(char::is_control) {
        return Err(LlmError::InvalidEndpoint("api_key"));
    }
    Ok(api_key.to_string())
}

fn normalize_base(raw: &str) -> Result<String, LlmError> {
    let trimmed = raw.trim();
    let base = if trimmed.is_empty() { DEFAULT_BASE } else { trimmed };
    if base.len() > 512 {
        return Err(LlmError::InvalidEndpoint("base_url"));
    }
    let no_slash = base.trim_end_matches('/');
    if no_slash.eq_ignore_ascii_case(super::local::LOCAL_LLM_BASE_URL) || no_slash.starts_with("local://klar") {
        return Ok(super::local::LOCAL_LLM_BASE_URL.to_string());
    }
    if !(no_slash.starts_with("http://") || no_slash.starts_with("https://")) {
        return Err(LlmError::InvalidEndpoint("base_url"));
    }
    if no_slash.contains('@') || no_slash.contains(char::is_whitespace) {
        return Err(LlmError::InvalidEndpoint("base_url"));
    }
    let parsed = url::Url::parse(no_slash).map_err(|_| LlmError::InvalidEndpoint("base_url"))?;
    if !parsed.username().is_empty() || parsed.password().is_some() || blocked_url(&parsed) {
        return Err(LlmError::InvalidEndpoint("base_url"));
    }
    let path = no_slash.splitn(4, '/').nth(3).unwrap_or("");
    if path.is_empty() {
        Ok(format!("{no_slash}/v1"))
    } else {
        Ok(no_slash.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_host_gets_v1() {
        let ep = LlmEndpoint::from_parts("https://api.openai.com", "sk-test", "gpt-4o-mini").unwrap();
        assert_eq!(ep.base_url, "https://api.openai.com/v1");
        assert_eq!(ep.chat_url(), "https://api.openai.com/v1/chat/completions");
        assert_eq!(ep.models_url(), "https://api.openai.com/v1/models");
        assert!(!ep.enable_thinking);
    }

    #[test]
    fn native_local_rust_llm_endpoint_is_local_and_valid() {
        let ep = LlmEndpoint::from_parts("local://klar-rust", "", "qwen3-0.6b-q4").unwrap();
        assert_eq!(ep.provider, LlmProviderKind::Local);
        assert!(ep.is_native_local());
        assert!(ep.is_local());
        assert!(!ep.enable_thinking);
    }

    #[test]
    fn thinking_defaults_off_and_can_be_set() {
        let off = LlmEndpoint::from_parts("http://127.0.0.1:11434/v1", "k", "m").unwrap();
        assert!(!off.public().enable_thinking);
        assert_eq!(serde_json::to_value(off.chat_template_kwargs()).unwrap()["enable_thinking"], false);
        let on = off.with_thinking(true);
        assert!(on.enable_thinking);
        assert!(on.public().enable_thinking);
        assert!(!LlmPublic::empty().enable_thinking);
        assert!(on.chat_template_kwargs().is_none());
    }

    #[test]
    fn thinking_payload_matches_provider() {
        let local = LlmEndpoint::from_parts("http://192.168.178.15:8000/v1", "", "Qwen3").unwrap().with_provider(LlmProviderKind::Lemonade);
        assert!(local.thinking_extras().chat_template_kwargs.is_some());
        assert!(local.clone().with_thinking(true).thinking_extras().chat_template_kwargs.is_none());

        let openai = LlmEndpoint::from_parts("https://api.openai.com/v1", "k", "gpt-4o-mini").unwrap();
        assert!(openai.thinking_extras().chat_template_kwargs.is_none());
        assert!(openai.thinking_extras().reasoning_effort.is_none());
        let o3 = LlmEndpoint::from_parts("https://api.openai.com/v1", "k", "o3-mini").unwrap();
        assert_eq!(o3.thinking_extras().reasoning_effort, Some("none"));
        assert_eq!(o3.with_thinking(true).thinking_extras().reasoning_effort, Some("medium"));

        let anthropic = LlmEndpoint::from_parts("https://api.anthropic.com/v1", "k", "claude-sonnet-4-5").unwrap();
        assert!(anthropic.thinking_extras().thinking.is_none());
        assert_eq!(anthropic.with_thinking(true).thinking_extras().thinking.unwrap().kind, "enabled");

        let google = LlmEndpoint::from_parts("https://generativelanguage.googleapis.com/v1beta/openai/", "k", "gemini-2.5-flash").unwrap();
        assert_eq!(google.thinking_extras().reasoning_effort, Some("none"));
        assert!(google.thinking_extras().extra_body.is_some());
        assert_eq!(google.with_thinking(true).thinking_extras().reasoning_effort, Some("medium"));

        let ollama = LlmEndpoint::from_parts("http://127.0.0.1:11434/v1", "", "qwen3:4b").unwrap().with_provider(LlmProviderKind::Ollama);
        assert_eq!(ollama.thinking_extras().think, Some(false));
        assert!(ollama.thinking_extras().chat_template_kwargs.is_some());
        assert_eq!(ollama.with_thinking(true).thinking_extras().think, None);
    }

    #[test]
    fn discovery_skips_model_name() {
        let ep = LlmEndpoint::for_discovery("http://127.0.0.1:11434/v1", "").unwrap();
        assert_eq!(ep.models_url(), "http://127.0.0.1:11434/v1/models");
        assert!(ep.model.is_empty());
    }

    #[test]
    fn ollama_keeps_v1_path() {
        let ep = LlmEndpoint::from_parts("http://192.168.1.8:11434/v1", "", "llama3").unwrap();
        assert_eq!(ep.base_url, "http://192.168.1.8:11434/v1");
    }

    #[test]
    fn lemonade_open_ai_port_is_lemonade() {
        assert_eq!(LlmProviderKind::from_url("http://192.168.178.15:8000/v1"), LlmProviderKind::Lemonade);
        let raw = serde_json::from_str::<LlmProviderKind>("\"unknown-host\"").unwrap();
        assert_eq!(raw, LlmProviderKind::Custom);
    }

    #[test]
    fn rejects_userinfo_and_file() {
        assert!(LlmEndpoint::from_parts("https://u:p@api.openai.com/v1", "k", "m").is_err());
        assert!(LlmEndpoint::from_parts("file:///etc/passwd", "k", "m").is_err());
        assert!(LlmEndpoint::from_parts("https://api.openai.com/v1", "k", "").is_err());
    }

    #[test]
    fn rejects_link_local_and_metadata_hosts() {
        assert!(LlmEndpoint::from_parts("http://169.254.169.254/v1", "k", "m").is_err());
        assert!(LlmEndpoint::from_parts("http://169.254.1.1:80/v1", "k", "m").is_err());
        assert!(LlmEndpoint::from_parts("http://metadata.google.internal/v1", "k", "m").is_err());
        assert!(LlmEndpoint::from_parts("http://METADATA.GOOGLE.INTERNAL./v1", "k", "m").is_err());
        assert!(LlmEndpoint::from_parts("http://metadata/v1", "k", "m").is_err());
        assert!(LlmEndpoint::for_discovery("http://[fe80::1]/v1", "").is_err());
        assert!(LlmEndpoint::from_parts("http://127.0.0.1:11434/v1", "", "llama3").is_ok());
        assert!(LlmEndpoint::from_parts("http://[::1]:11434/v1", "", "llama3").is_ok());
        assert!(LlmEndpoint::from_parts("http://192.168.1.8:11434/v1", "", "llama3").is_ok());
        assert!(LlmEndpoint::from_parts("http://10.0.0.5:11434/v1", "", "m").is_ok());
        assert!(LlmEndpoint::from_parts("http://172.16.0.8:11434/v1", "", "m").is_ok());
        assert!(LlmEndpoint::from_parts("http://172.31.255.1:11434/v1", "", "m").is_ok());
    }

    #[test]
    fn debug_hides_key() {
        let ep = LlmEndpoint::from_parts("https://api.openai.com/v1", "sk-secret", "m").unwrap();
        let text = format!("{ep:?}");
        assert!(!text.contains("sk-secret"));
        assert!(text.contains("***"));
    }

    #[test]
    fn detects_local_vs_cloud_endpoints() {
        assert!(LlmEndpoint::from_parts("http://127.0.0.1:8000/v1", "", "m").unwrap().is_local());
        assert!(LlmEndpoint::from_parts("http://192.168.178.15:8000/v1", "", "m").unwrap().is_local());
        assert!(LlmEndpoint::from_parts("http://10.0.0.5:11434/v1", "", "m").unwrap().is_local());
        assert!(LlmEndpoint::from_parts("http://ollama.local:11434/v1", "", "m").unwrap().is_local());
        assert!(!LlmEndpoint::from_parts("https://api.openai.com/v1", "k", "m").unwrap().is_local());
        assert!(!LlmEndpoint::from_parts("https://api.anthropic.com/v1", "k", "m").unwrap().is_local());
    }
}
