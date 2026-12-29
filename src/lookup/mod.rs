//! Look up a factual question before the LLM may speak.
//!
//! Country size, population, capital and head of state come from Wikidata
//! (`wikidata.rs`). Anything else comes from the Wikipedia intro. The model
//! may only repeat what that text contains.

mod wikidata;

use crate::llm::target::{blocked_url, GuardedResolver};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use url::Url;
use wikidata::{shared_cache, wikidata_sentence_with, Cache};

pub use wikidata::{
    entity_label, fact_kind, fact_subject, measure_sentence, office_sentence, pick_country, plain_amount, preferred_value, spoken_number,
    wikidata_claims_url, wikidata_labels_url, wikidata_search_url,
};

const USER_AGENT: &str = "KlarNLU/2026.12 (https://github.com/FABBricate-IT-Solutions/klar-ha-nlu)";
const EXTRACT_MAX_CHARS: usize = 1200;
const SPEECH_MAX_CHARS: usize = 700;
const QUERY_MAX_CHARS: usize = 180;
const MAX_FETCH_BYTES: usize = 256 * 1024;
const FETCH_TIMEOUT: Duration = Duration::from_secs(4);

const GLUE: &[&str] = &[
    "der",
    "die",
    "das",
    "den",
    "dem",
    "des",
    "ein",
    "eine",
    "einer",
    "einem",
    "einen",
    "und",
    "oder",
    "ist",
    "sind",
    "war",
    "hat",
    "haben",
    "wie",
    "wer",
    "was",
    "welche",
    "welcher",
    "welches",
    "wo",
    "wann",
    "warum",
    "wieso",
    "von",
    "vom",
    "beim",
    "im",
    "am",
    "zu",
    "zum",
    "zur",
    "für",
    "fuer",
    "mit",
    "lautet",
    "heisst",
    "heißt",
    "name",
    "namen",
    "aktuell",
    "aktuelle",
    "aktueller",
    "aktuellen",
    "momentan",
    "derzeit",
    "the",
    "a",
    "an",
    "is",
    "are",
    "was",
    "of",
    "who",
    "what",
    "which",
    "where",
    "when",
    "why",
    "to",
    "for",
    "in",
    "on",
    "current",
    "currently",
    "now",
    "le",
    "la",
    "les",
    "du",
    "des",
    "de",
    "d",
    "l",
    "quel",
    "quelle",
    "qui",
    "est",
    "nom",
    "el",
    "los",
    "las",
    "del",
    "quien",
    "quién",
    "cual",
    "cuál",
    "es",
    "nombre",
    "il",
    "lo",
    "gli",
    "chi",
    "è",
    "come",
    "nome",
    "het",
    "een",
    "van",
    "wat",
    "hoe",
    "naam",
    "quem",
    "qual",
    "do",
    "da",
    "dos",
    "das",
    "denn",
    "mal",
    "bitte",
    "eigentlich",
    "doch",
    "eben",
    "halt",
    "einfach",
    "noch",
    "gerade",
    "auch",
    "schon",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LookupOut {
    pub facts: Vec<String>,
    pub instruction: String,
    pub miss: String,
    pub source_speech: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GroundOut {
    pub grounded: bool,
    pub speech: String,
}

pub(super) fn casefold(text: &str) -> String {
    text.to_lowercase().replace('ß', "ss")
}

pub(super) fn is_de(pack: &str) -> bool {
    pack == "de" || pack.starts_with("de-")
}

pub(super) fn words(text: &str) -> Vec<String> {
    let folded = casefold(text);
    let mut out = Vec::new();
    let mut chars = folded.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_digit() {
            let mut token = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() {
                    token.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(token);
        } else if ch.is_alphabetic() {
            let mut token = String::new();
            let mut count = 0usize;
            while let Some(&c) = chars.peek() {
                if c.is_alphabetic() {
                    token.push(c);
                    count += 1;
                    chars.next();
                } else {
                    break;
                }
            }
            if count >= 2 {
                out.push(token);
            }
        } else {
            chars.next();
        }
    }
    out
}

fn fold_alnum(text: &str) -> String {
    casefold(text).chars().filter(|ch| ch.is_alphanumeric()).collect()
}

pub(super) fn is_glue(word: &str) -> bool {
    GLUE.contains(&word)
}

fn take_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn lookup_query(text: &str) -> String {
    take_chars(&collapse_ws(text), QUERY_MAX_CHARS)
}

pub fn wiki_lang(pack: &str) -> String {
    let tag = pack.split('-').next().unwrap_or("en").to_ascii_lowercase();
    if (2..=3).contains(&tag.len()) && tag.bytes().all(|b| b.is_ascii_lowercase()) {
        tag
    } else {
        "en".to_string()
    }
}

pub fn search_url(pack: &str, query: &str) -> String {
    let base = format!("https://{}.wikipedia.org/w/api.php", wiki_lang(pack));
    Url::parse_with_params(
        &base,
        &[("action", "query"), ("list", "search"), ("srsearch", query), ("srlimit", "5"), ("format", "json"), ("utf8", "1")],
    )
    .map(String::from)
    .unwrap_or(base)
}

pub fn extract_url(pack: &str, title: &str) -> String {
    let base = format!("https://{}.wikipedia.org/w/api.php", wiki_lang(pack));
    Url::parse_with_params(
        &base,
        &[
            ("action", "query"),
            ("prop", "extracts"),
            ("exintro", "1"),
            ("explaintext", "1"),
            ("redirects", "1"),
            ("titles", title),
            ("format", "json"),
            ("utf8", "1"),
        ],
    )
    .map(String::from)
    .unwrap_or(base)
}

pub fn search_title(payload: &Value, query: &str) -> String {
    let Some(rows) = payload.get("query").and_then(|q| q.get("search")).and_then(Value::as_array) else {
        return String::new();
    };
    let mut titles = Vec::new();
    for row in rows.iter().take(5) {
        let Some(title) = row.get("title").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) else {
            continue;
        };
        let folded = casefold(title);
        if folded.starts_with("liste ")
            || folded.starts_with("list of ")
            || folded.starts_with("begriffsklärung")
            || folded.starts_with("disambiguation")
        {
            continue;
        }
        titles.push(title.to_string());
    }
    if titles.is_empty() {
        return String::new();
    }
    let needles: Vec<String> = words(query).into_iter().filter(|w| !is_glue(w) && w.chars().count() >= 4).collect();
    let mut best_score = 0usize;
    let mut best_title = String::new();
    for title in &titles {
        let score = title_score(title, &needles);
        if score > best_score {
            best_score = score;
            best_title = title.clone();
        }
    }
    if best_score > 0 {
        best_title
    } else {
        titles[0].clone()
    }
}

fn title_score(title: &str, needles: &[String]) -> usize {
    let folded_full = casefold(title);
    let folded = folded_full.split('(').next().unwrap_or("").trim();
    let mut score: usize = needles.iter().filter(|w| folded.contains(w.as_str())).map(|w| w.chars().count()).sum();
    if needles.iter().any(|w| w == folded) {
        score += 100;
    }
    score
}

pub fn intro_text(payload: &Value) -> String {
    let Some(pages) = payload.get("query").and_then(|q| q.get("pages")).and_then(Value::as_object) else {
        return String::new();
    };
    for page in pages.values() {
        let Some(obj) = page.as_object() else {
            continue;
        };
        if obj.contains_key("missing") {
            continue;
        }
        let extract = collapse_ws(obj.get("extract").and_then(Value::as_str).unwrap_or(""));
        if !extract.is_empty() {
            return take_chars(&extract, EXTRACT_MAX_CHARS);
        }
    }
    String::new()
}

pub fn lookup_miss(pack: &str) -> &'static str {
    let base = pack.split('-').next().unwrap_or("en");
    match base {
        "de" => "Dazu habe ich keine aktuelle Quelle.",
        "fr" => "Je n'ai pas de source à jour pour ça.",
        _ => "I don't have a current source for that.",
    }
}

pub fn lookup_instruction(pack: &str, facts: &[String]) -> String {
    let source = facts.iter().filter(|f| !f.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n");
    if is_de(pack) {
        format!(
            "Beantworte nur aus dem folgenden Text. Erfinde nichts und nutze kein eigenes Wissen. \
             Wenn der Text die Antwort nicht enthält, sage genau: Das steht in der Quelle nicht. \
             Wiederhole die Frage nicht.\n\nQuelle:\n{source}"
        )
    } else {
        format!(
            "Answer only from the following text. Do not invent anything and do not use your own knowledge. \
             If the text does not contain the answer, say exactly: The source does not say. \
             Do not repeat the question.\n\nSource:\n{source}"
        )
    }
}

pub fn source_speech(facts: &[String]) -> String {
    let text = facts.iter().map(|f| f.trim()).filter(|f| !f.is_empty()).collect::<Vec<_>>().join(" ");
    if text.chars().count() <= SPEECH_MAX_CHARS {
        return text;
    }
    let cut = take_chars(&text, SPEECH_MAX_CHARS);
    let dot_ascii = cut.rfind(". ").map(|byte_idx| (cut[..byte_idx].chars().count(), byte_idx + 1));
    let dot_cjk = cut.rfind('。').map(|byte_idx| (cut[..byte_idx].chars().count(), byte_idx + '。'.len_utf8()));
    let best = match (dot_ascii, dot_cjk) {
        (Some(a), Some(b)) => Some(if a.0 >= b.0 { a } else { b }),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    if let Some((char_idx, end_byte)) = best {
        if char_idx >= 80 {
            return cut[..end_byte].to_string();
        }
    }
    let prefix = cut.rsplit_once(' ').map_or(cut.as_str(), |(left, _)| left);
    format!("{}.", prefix.trim_end_matches([' ', ',', ';']))
}

pub fn echoes_question(asked: &str, reply: &str) -> bool {
    let left = fold_alnum(asked);
    !left.is_empty() && left == fold_alnum(reply)
}

pub fn grounded(asked: &str, reply: &str, source: &str) -> bool {
    if reply.trim().is_empty() || echoes_question(asked, reply) {
        return false;
    }
    let known: HashSet<String> = words(source).into_iter().collect();
    let asked_words: HashSet<String> = words(asked).into_iter().collect();
    let extra: Vec<String> = words(reply).into_iter().filter(|w| !is_glue(w) && !asked_words.contains(w)).collect();
    !extra.is_empty() && extra.iter().all(|w| known.contains(w))
}

fn shared_http() -> Result<&'static reqwest::Client, String> {
    static CELL: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(FETCH_TIMEOUT)
            .connect_timeout(Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::none())
            .dns_resolver(Arc::new(GuardedResolver::system()))
            .build()
            .map_err(|err| err.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

async fn fetch_url(url: &str) -> String {
    let Ok(parsed) = Url::parse(url) else {
        return String::new();
    };
    if !matches!(parsed.scheme(), "http" | "https") || blocked_url(&parsed) {
        return String::new();
    }
    let Ok(client) = shared_http() else {
        return String::new();
    };
    let resp = match client.get(parsed).header(reqwest::header::USER_AGENT, USER_AGENT).send().await {
        Ok(resp) => resp,
        Err(err) => {
            tracing::warn!("Quelle nicht erreichbar: {err}");
            return String::new();
        }
    };
    if !resp.status().is_success() {
        tracing::warn!("Quelle nicht erreichbar: HTTP {}", resp.status());
        return String::new();
    }
    let mut buf = Vec::new();
    let mut stream = resp;
    while let Ok(Some(chunk)) = stream.chunk().await {
        let take = chunk.len().min(MAX_FETCH_BYTES.saturating_sub(buf.len()));
        buf.extend_from_slice(&chunk[..take]);
        if buf.len() >= MAX_FETCH_BYTES {
            break;
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

pub(super) fn parse_json(raw: &str) -> Value {
    if raw.trim().is_empty() {
        return Value::Object(Default::default());
    }
    serde_json::from_str(raw).unwrap_or_else(|_| Value::Object(Default::default()))
}

pub async fn lookup_facts_with<F, Fut>(pack: &str, text: &str, fetch: F) -> Vec<String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = String>,
{
    let cache = Mutex::new(Cache::default());
    lookup_facts_cached(pack, text, &cache, &fetch).await
}

async fn lookup_facts_cached<F, Fut>(pack: &str, text: &str, cache: &Mutex<Cache>, fetch: &F) -> Vec<String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = String>,
{
    let query = lookup_query(text);
    if query.is_empty() {
        return Vec::new();
    }
    let kind = fact_kind(&query);
    let subject = if kind.is_empty() { String::new() } else { fact_subject(&query, kind) };
    if !kind.is_empty() && !subject.is_empty() {
        let sentence = wikidata_sentence_with(pack, kind, &subject, cache, fetch).await;
        if !sentence.is_empty() {
            return vec![sentence];
        }
    }
    let raw_search = fetch(search_url(pack, &query)).await;
    let title = search_title(&parse_json(&raw_search), &query);
    if title.is_empty() {
        return Vec::new();
    }
    let raw_page = fetch(extract_url(pack, &title)).await;
    let intro = intro_text(&parse_json(&raw_page));
    if intro.is_empty() {
        return Vec::new();
    }
    vec![format!("{title}. {intro}")]
}

pub async fn run_lookup(pack: &str, text: &str) -> LookupOut {
    let facts = lookup_facts_cached(pack, text, shared_cache(), &|url| async move { fetch_url(&url).await }).await;
    build_lookup_out(pack, facts)
}

pub fn build_lookup_out(pack: &str, facts: Vec<String>) -> LookupOut {
    let instruction = if facts.is_empty() { String::new() } else { lookup_instruction(pack, &facts) };
    let source = if facts.is_empty() { String::new() } else { source_speech(&facts) };
    LookupOut { facts, instruction, miss: lookup_miss(pack).to_string(), source_speech: source }
}

pub fn ground_reply(asked: &str, reply: &str, facts: &[String]) -> GroundOut {
    let source = facts.join("\n");
    if grounded(asked, reply, &source) {
        GroundOut { grounded: true, speech: reply.to_string() }
    } else {
        GroundOut { grounded: false, speech: source_speech(facts) }
    }
}

#[cfg(test)]
mod tests;
