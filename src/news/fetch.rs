//! SSRF-guarded HTTP fetching and bounded LRU caches for news feeds and articles.

use super::feeds::http_url;
use crate::llm::target::{blocked_url, GuardedResolver};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use url::Url;

pub const UA: &str = "KlarNLU/2026.12 (Home Assistant news briefing)";
pub const BROWSER_UA: &str = "Mozilla/5.0";
pub const MAX_FETCH_BYTES: usize = 256 * 1024;
const FEED_CACHE_TTL: Duration = Duration::from_secs(120);
const CACHE_MAX: usize = 32;

#[derive(Default)]
struct FeedCache {
    entries: VecDeque<(String, Instant, String)>,
}

impl FeedCache {
    fn get(&mut self, url: &str) -> Option<String> {
        let idx = self.entries.iter().position(|(k, _, _)| k == url)?;
        let (k, stamp, body) = self.entries.remove(idx)?;
        if stamp.elapsed() > FEED_CACHE_TTL {
            return None;
        }
        let out = body.clone();
        self.entries.push_back((k, stamp, body));
        Some(out)
    }

    fn put(&mut self, url: String, body: String) {
        if let Some(idx) = self.entries.iter().position(|(k, _, _)| k == &url) {
            self.entries.remove(idx);
        }
        self.entries.push_back((url, Instant::now(), body));
        while self.entries.len() > CACHE_MAX {
            self.entries.pop_front();
        }
    }
}

#[derive(Default)]
pub(super) struct ArticleCache {
    entries: VecDeque<(String, String)>,
}

impl ArticleCache {
    pub(super) fn get(&mut self, url: &str) -> Option<String> {
        let idx = self.entries.iter().position(|(k, _)| k == url)?;
        let (k, body) = self.entries.remove(idx)?;
        let out = body.clone();
        self.entries.push_back((k, body));
        Some(out)
    }

    pub(super) fn put(&mut self, url: String, body: String) {
        if let Some(idx) = self.entries.iter().position(|(k, _)| k == &url) {
            self.entries.remove(idx);
        }
        self.entries.push_back((url, body));
        while self.entries.len() > CACHE_MAX {
            self.entries.pop_front();
        }
    }
}

fn shared_feed_cache() -> &'static Mutex<FeedCache> {
    static CELL: OnceLock<Mutex<FeedCache>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(FeedCache::default()))
}

pub(super) fn shared_article_cache() -> &'static Mutex<ArticleCache> {
    static CELL: OnceLock<Mutex<ArticleCache>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(ArticleCache::default()))
}

fn shared_http() -> Result<&'static reqwest::Client, String> {
    static CELL: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::limited(5))
            .dns_resolver(Arc::new(GuardedResolver::system()))
            .build()
            .map_err(|err| err.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn decode_bytes(raw: &[u8], content_type: Option<&str>) -> String {
    let latin1 = content_type
        .map(str::to_ascii_lowercase)
        .is_some_and(|ct| ct.contains("iso-8859-1") || ct.contains("latin-1") || ct.contains("latin1"));
    if latin1 {
        return raw.iter().map(|&b| b as char).collect();
    }
    match std::str::from_utf8(raw) {
        Ok(valid) => valid.to_string(),
        Err(_) => raw.iter().map(|&b| b as char).collect(),
    }
}

async fn read_capped(mut resp: reqwest::Response) -> String {
    let ct = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(str::to_string);
    let mut buf = Vec::new();
    while let Ok(Some(chunk)) = resp.chunk().await {
        let take = chunk.len().min(MAX_FETCH_BYTES.saturating_sub(buf.len()));
        buf.extend_from_slice(&chunk[..take]);
        if buf.len() >= MAX_FETCH_BYTES {
            break;
        }
    }
    decode_bytes(&buf, ct.as_deref())
}

pub(super) async fn fetch_raw(url: &str, timeout_secs: u64, user_agent: &str) -> String {
    let clean = http_url(url);
    if clean.is_empty() {
        return String::new();
    }
    let Ok(parsed) = Url::parse(&clean) else {
        return String::new();
    };
    if !matches!(parsed.scheme(), "http" | "https") || blocked_url(&parsed) {
        return String::new();
    }
    if let Some(hit) = shared_feed_cache().lock().get(&clean) {
        return hit;
    }
    let Ok(client) = shared_http() else {
        return String::new();
    };
    let ua = if user_agent.is_empty() { UA } else { user_agent };
    let resp = match client.get(parsed).timeout(Duration::from_secs(timeout_secs)).header(reqwest::header::USER_AGENT, ua).send().await {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!("Nachrichten-Feed nicht erreichbar: {err}");
            return String::new();
        }
    };
    if !resp.status().is_success() {
        tracing::warn!("Nachrichten-Feed nicht erreichbar: HTTP {}", resp.status());
        return String::new();
    }
    let text = read_capped(resp).await;
    shared_feed_cache().lock().put(clean, text.clone());
    text
}

pub(super) async fn post_form(url: &str, body: &str, timeout_secs: u64) -> String {
    let clean = http_url(url);
    if clean.is_empty() {
        return String::new();
    }
    let Ok(parsed) = Url::parse(&clean) else {
        return String::new();
    };
    if !matches!(parsed.scheme(), "http" | "https") || blocked_url(&parsed) {
        return String::new();
    }
    let Ok(client) = shared_http() else {
        return String::new();
    };
    let resp = match client
        .post(parsed)
        .timeout(Duration::from_secs(timeout_secs))
        .header(reqwest::header::USER_AGENT, BROWSER_UA)
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded;charset=UTF-8")
        .body(body.to_string())
        .send()
        .await
    {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!("Nachrichten-Feed nicht erreichbar: {err}");
            return String::new();
        }
    };
    if !resp.status().is_success() {
        tracing::warn!("Nachrichten-Feed nicht erreichbar: HTTP {}", resp.status());
        return String::new();
    }
    read_capped(resp).await
}
