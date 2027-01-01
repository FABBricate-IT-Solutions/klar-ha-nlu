//! Wikidata structured-fact lookup (area, population, capital, head of state/government).

use super::{casefold, is_de, is_glue, parse_json, words};
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use url::Url;

const CACHE_TTL: Duration = Duration::from_secs(6 * 60 * 60);
const CACHE_MAX: usize = 256;

const KINDS: &[(&str, &[&str])] = &[
    (
        "area",
        &[
            "gross",
            "groesse",
            "größe",
            "fläche",
            "flaeche",
            "quadratmeter",
            "quadratmetern",
            "quadratkilometer",
            "quadratkilometern",
            "km2",
            "area",
            "size",
            "big",
            "large",
            "superficie",
            "surface",
            "grand",
            "grande",
            "oppervlakte",
            "groot",
        ],
    ),
    (
        "population",
        &[
            "einwohner",
            "bevölkerung",
            "bevoelkerung",
            "population",
            "habitants",
            "habitantes",
            "abitanti",
            "inwoners",
            "bevolking",
            "popolazione",
            "población",
            "poblacion",
            "população",
            "populacao",
        ],
    ),
    (
        "head",
        &[
            "präsident",
            "praesident",
            "präsidenten",
            "praesidenten",
            "präsidentin",
            "praesidentin",
            "bundespräsident",
            "bundespraesident",
            "bundespräsidenten",
            "bundespraesidenten",
            "president",
            "presidents",
            "président",
            "présidente",
            "presidente",
            "presidenta",
            "staatsoberhaupt",
            "staatsoberhaupts",
        ],
    ),
    (
        "government",
        &[
            "kanzler",
            "kanzlers",
            "kanzlerin",
            "bundeskanzler",
            "bundeskanzlers",
            "chancellor",
            "chancelier",
            "regierungschef",
            "regierungschefs",
            "premierminister",
            "premierministers",
            "premierministerin",
            "premier",
            "canciller",
            "cancelliere",
        ],
    ),
    ("capital", &["hauptstadt", "capital", "capitale", "hoofdstad"]),
];

const SKIP_ENTITY: &[&str] = &["song", "album", "film", "submarine", "olymp", "former", "television", "bicycle", "football", "painting"];
const COUNTRY_DESC: &[&str] = &["country", "republik", "republic", "kingdom", "königreich", "staat", "land in"];
const REGION_DESC: &[&str] = &["federated state", "state in", "bundesland"];
const CONTINENT_DESC: &[&str] = &["continent", "kontinent"];

pub fn fact_kind(text: &str) -> &'static str {
    let bag: HashSet<String> = words(text).into_iter().collect();
    for (kind, cues) in KINDS {
        if cues.iter().any(|cue| bag.contains(*cue)) {
            return kind;
        }
    }
    ""
}

pub fn fact_subject(text: &str, kind: &str) -> String {
    let cues: HashSet<&str> =
        KINDS.iter().find(|(name, _)| *name == kind).map(|(_, list)| list.iter().copied().collect()).unwrap_or_default();
    let tokens = words(text);
    let kept: Vec<&str> = tokens
        .iter()
        .map(String::as_str)
        .filter(|w| {
            !is_glue(w)
                && !cues.contains(w)
                && !matches!(
                    *w,
                    "viele"
                        | "viel"
                        | "how"
                        | "many"
                        | "name"
                        | "namen"
                        | "heißt"
                        | "heisst"
                        | "aktuell"
                        | "aktuelle"
                        | "aktueller"
                        | "aktuellen"
                        | "derzeit"
                        | "derzeitige"
                        | "derzeitiger"
                        | "momentan"
                        | "jetzt"
                        | "current"
                        | "currently"
                        | "called"
                )
        })
        .collect();
    if !kept.is_empty() {
        return kept.join(" ");
    }
    if tokens.iter().any(|w| matches!(w.as_str(), "bundespräsident" | "bundespraesident" | "bundeskanzler")) {
        return "deutschland".to_string();
    }
    String::new()
}

/// Generate fallback Wikidata search candidates handling German/English genitive forms
/// (e.g. `"deutschlands"` → `"deutschland"`, `"deutsch deutschland"` → `"deutschland"`).
pub(crate) fn subject_search_candidates(subject: &str) -> Vec<String> {
    let clean = subject.trim();
    if clean.is_empty() {
        return Vec::new();
    }
    let mut out = vec![clean.to_string()];
    let mut push_unique = |cand: String| {
        let t = cand.trim();
        if !t.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    };
    let strip_genitive = |word: &str| -> Option<String> {
        if let Some(base) = word.strip_suffix("'s").or_else(|| word.strip_suffix("’s")) {
            if base.chars().count() >= 3 {
                return Some(base.to_string());
            }
        }
        if word.chars().count() >= 5 && word.ends_with('s') && !word.ends_with("ss") && !word.ends_with("us") {
            return Some(word[..word.len() - 1].to_string());
        }
        None
    };
    if let Some(stripped) = strip_genitive(clean) {
        push_unique(stripped);
    }
    let parts: Vec<&str> = clean.split_whitespace().collect();
    if parts.len() > 1 {
        if let Some(&last) = parts.last() {
            push_unique(last.to_string());
            if let Some(stripped) = strip_genitive(last) {
                push_unique(stripped);
            }
        }
    }
    out
}

pub fn pick_country(payload: &Value) -> String {
    let Some(rows) = payload.get("search").and_then(Value::as_array) else {
        return String::new();
    };
    let mut found = Vec::new();
    for row in rows.iter().take(5) {
        let Some(eid) = row.get("id").and_then(Value::as_str) else {
            continue;
        };
        let desc = casefold(row.get("description").and_then(Value::as_str).unwrap_or(""));
        if !eid.starts_with('Q') || SKIP_ENTITY.iter().any(|hint| desc.contains(hint)) {
            continue;
        }
        found.push((eid.to_string(), desc));
    }
    for hints in [COUNTRY_DESC, REGION_DESC, CONTINENT_DESC] {
        for (eid, desc) in &found {
            if hints.iter().any(|hint| desc.contains(hint)) {
                return eid.clone();
            }
        }
    }
    String::new()
}

pub fn preferred_value<'a>(payload: &'a Value, prop: &str) -> Option<&'a Value> {
    let rows = payload.get("claims").and_then(|c| c.get(prop)).and_then(Value::as_array)?;
    if rows.is_empty() {
        return None;
    }
    let chosen = rows.iter().find(|row| row.get("rank").and_then(Value::as_str) == Some("preferred")).unwrap_or(&rows[0]);
    let mainsnak = chosen.get("mainsnak")?;
    if mainsnak.get("snaktype").and_then(Value::as_str) != Some("value") {
        return None;
    }
    mainsnak.get("datavalue").and_then(|dv| dv.get("value"))
}

pub fn plain_amount(value: &Value) -> String {
    let raw = value.get("amount").and_then(Value::as_str).unwrap_or("").trim_start_matches('+');
    if raw.is_empty() {
        return String::new();
    }
    let Ok(number) = raw.parse::<f64>() else {
        return String::new();
    };
    if number >= 100.0 {
        format!("{}", number.round() as i64)
    } else {
        raw.to_string()
    }
}

pub fn entity_label(payload: &Value, eid: &str, lang: &str) -> String {
    let Some(labels) = payload.get("entities").and_then(|e| e.get(eid)).and_then(|e| e.get("labels")).and_then(Value::as_object) else {
        return String::new();
    };
    for code in [lang, "en", "mul"] {
        if let Some(val) =
            labels.get(code).and_then(|row| row.get("value")).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
        {
            return val.to_string();
        }
    }
    String::new()
}

pub fn spoken_number(amount: &str, pack: &str) -> String {
    if amount.is_empty() || !amount.bytes().all(|b| b.is_ascii_digit()) {
        return amount.to_string();
    }
    let Ok(number) = amount.parse::<u64>() else {
        return amount.to_string();
    };
    if number < 1_000_000 {
        return amount.to_string();
    }
    let de = is_de(pack);
    let rounded = ((number as f64 / 1_000_000.0) * 10.0).round() / 10.0;
    let shown = if (rounded - rounded.round()).abs() < 0.05 {
        format!("{}", rounded.round() as u64)
    } else if de {
        format!("{rounded:.1}").replace('.', ",")
    } else {
        format!("{rounded:.1}")
    };
    let word = if de {
        if shown == "1" {
            "Million"
        } else {
            "Millionen"
        }
    } else {
        "million"
    };
    format!("{shown} {word}")
}

pub fn measure_sentence(pack: &str, kind: &str, place: &str, amount: &str) -> String {
    let de = is_de(pack);
    match kind {
        "area" if de => format!("{place} hat eine Fläche von {amount} Quadratkilometern."),
        "area" => format!("{place} has an area of {amount} square kilometres."),
        "population" if de => format!("{place} hat {} Einwohner.", spoken_number(amount, pack)),
        "population" => format!("{place} has a population of {}.", spoken_number(amount, pack)),
        _ => String::new(),
    }
}

pub fn office_sentence(pack: &str, kind: &str, place: &str, who: &str) -> String {
    let de = is_de(pack);
    match kind {
        "head" if de => format!("Staatsoberhaupt von {place} ist {who}."),
        "head" => format!("The head of state of {place} is {who}."),
        "government" if de => format!("Regierungschef von {place} ist {who}."),
        "government" => format!("The head of government of {place} is {who}."),
        "capital" if de => format!("Die Hauptstadt von {place} ist {who}."),
        "capital" => format!("The capital of {place} is {who}."),
        _ => String::new(),
    }
}

pub fn wikidata_search_url(lang: &str, subject: &str) -> String {
    let base = "https://www.wikidata.org/w/api.php";
    Url::parse_with_params(
        base,
        &[("action", "wbsearchentities"), ("search", subject), ("language", lang), ("type", "item"), ("format", "json"), ("limit", "5")],
    )
    .map(String::from)
    .unwrap_or_else(|_| base.to_string())
}

pub fn wikidata_claims_url(eid: &str, prop: &str) -> String {
    let base = "https://www.wikidata.org/w/api.php";
    Url::parse_with_params(base, &[("action", "wbgetclaims"), ("entity", eid), ("property", prop), ("format", "json")])
        .map(String::from)
        .unwrap_or_else(|_| base.to_string())
}

pub fn wikidata_labels_url(ids: &[&str], lang: &str) -> String {
    let base = "https://www.wikidata.org/w/api.php";
    let languages = if lang == "en" { "en|mul".to_string() } else { format!("{lang}|en|mul") };
    let joined = ids.join("|");
    Url::parse_with_params(
        base,
        &[
            ("action", "wbgetentities"),
            ("ids", joined.as_str()),
            ("props", "labels"),
            ("languages", languages.as_str()),
            ("format", "json"),
        ],
    )
    .map(String::from)
    .unwrap_or_else(|_| base.to_string())
}

fn prop_for_kind(kind: &str) -> &'static str {
    match kind {
        "area" => "P2046",
        "population" => "P1082",
        "head" => "P35",
        "government" => "P6",
        "capital" => "P36",
        _ => "",
    }
}

#[derive(Default)]
pub(super) struct Cache {
    entries: HashMap<(String, String, String), (Instant, String)>,
}

impl Cache {
    fn get(&mut self, key: &(String, String, String)) -> Option<String> {
        let (stamp, value) = self.entries.get(key)?;
        if stamp.elapsed() < CACHE_TTL {
            return Some(value.clone());
        }
        self.entries.remove(key);
        None
    }

    fn put(&mut self, key: (String, String, String), value: String) {
        if self.entries.len() >= CACHE_MAX {
            self.entries.retain(|_, (stamp, _)| stamp.elapsed() < CACHE_TTL);
            if self.entries.len() >= CACHE_MAX {
                if let Some(oldest) = self.entries.iter().min_by_key(|(_, (stamp, _))| *stamp).map(|(k, _)| k.clone()) {
                    self.entries.remove(&oldest);
                }
            }
        }
        self.entries.insert(key, (Instant::now(), value));
    }
}

pub(super) fn shared_cache() -> &'static Mutex<Cache> {
    static CELL: OnceLock<Mutex<Cache>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(Cache::default()))
}

pub(super) async fn wikidata_sentence_with<F, Fut>(pack: &str, kind: &str, subject: &str, cache: &Mutex<Cache>, fetch: &F) -> String
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = String>,
{
    let key = (pack.to_string(), kind.to_string(), casefold(subject));
    if let Some(hit) = cache.lock().get(&key) {
        return hit;
    }
    let sentence = wikidata_sentence_live(pack, kind, subject, fetch).await;
    if !sentence.is_empty() {
        cache.lock().put(key, sentence.clone());
    }
    sentence
}

async fn wikidata_sentence_live<F, Fut>(pack: &str, kind: &str, subject: &str, fetch: &F) -> String
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = String>,
{
    let lang = if is_de(pack) { "de" } else { "en" };
    let prop = prop_for_kind(kind);
    if prop.is_empty() {
        return String::new();
    }
    let mut eid = String::new();
    for cand in subject_search_candidates(subject) {
        let found = pick_country(&parse_json(&fetch(wikidata_search_url(lang, &cand)).await));
        if !found.is_empty() {
            eid = found;
            break;
        }
    }
    if eid.is_empty() {
        return String::new();
    }
    let claims = parse_json(&fetch(wikidata_claims_url(&eid, prop)).await);
    let Some(value) = preferred_value(&claims, prop) else {
        return String::new();
    };
    if let Some(target_id) = value.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        let labels = parse_json(&fetch(wikidata_labels_url(&[&eid, target_id], lang)).await);
        let place = {
            let found = entity_label(&labels, &eid, lang);
            if found.is_empty() {
                subject.to_string()
            } else {
                found
            }
        };
        let who = entity_label(&labels, target_id, lang);
        return if who.is_empty() { String::new() } else { office_sentence(pack, kind, &place, &who) };
    }
    let amount = plain_amount(value);
    if amount.is_empty() {
        return String::new();
    }
    let labels = parse_json(&fetch(wikidata_labels_url(&[&eid], lang)).await);
    let place = {
        let found = entity_label(&labels, &eid, lang);
        if found.is_empty() {
            subject.to_string()
        } else {
            found
        }
    };
    measure_sentence(pack, kind, &place, &amount)
}
