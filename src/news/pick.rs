//! Story picking, follow-up topic matching and spoken news-briefing composition.

use super::feeds::{bare_topic, READ_ALOUD, READ_STEM};
use super::parse::Story;
use crate::lang::LangId;
use std::collections::HashSet;

pub const BRIEFING_LIMIT: usize = 5;

const ASKED: &[&str] = &[
    "möchtest du",
    "möchten sie",
    "moechten sie",
    "willst du",
    "wollen sie",
    "mehr erfahren",
    "mehr über",
    "mehr ueber",
    "mehr hören",
    "soll ich",
    "would you like",
    "want to hear",
    "hear more",
    "learn more",
    "shall i",
    "more detail",
    "any of those",
    "einer der",
    "もっと",
    "詳しく",
    "了解",
    "详情",
    "詳情",
    "더 듣",
    "더 알",
    "और सुन",
    "और जान",
    "المزيد",
    "เพิ่ม",
    "en savoir",
    "saber más",
    "saber mas",
];

const QUESTION_END: &[char] = &['?', '？', '؟', ';'];
const TRAILING_QUOTES: &[char] = &[' ', '\t', '\n', '"', '\'', '»', '”', '’', ')', '」', '』'];

const STORY_STOP_EXTRA: &[&str] = &[
    "die",
    "der",
    "das",
    "den",
    "dem",
    "des",
    "und",
    "oder",
    "mit",
    "von",
    "zu",
    "zur",
    "zum",
    "sie",
    "mir",
    "bitte",
    "eine",
    "einer",
    "einem",
    "eines",
    "ja",
    "ueber",
    "über",
    "darueber",
    "darüber",
    "dazu",
    "news",
    "nachricht",
    "nachrichten",
    "meldung",
    "meldungen",
    "artikel",
    "article",
    "diese",
    "dieser",
    "dieses",
    "diesem",
    "diesen",
    "mehr",
    "ich",
    "du",
    "dich",
    "dir",
    "im",
    "in",
    "fuer",
    "für",
    "fall",
    "aehm",
    "aeh",
    "kannst",
    "koennen",
    "moechte",
    "moechten",
    "erfahren",
    "genauer",
    "genaue",
    "vollstaendig",
    "aktuelle",
    "aktuellen",
    "aktueller",
    "aktuelles",
    "alle",
    "allen",
    "allem",
    "aller",
    "alles",
    "all",
    "gib",
    "give",
    "digitale",
    "digitalen",
    "digitaler",
    "digitales",
    "mal",
    "noch",
];

const LAST_STORY: &[&str] = &["letzte", "letzten", "letzter", "letztes", "last"];
const STORY_CUES: &[&str] =
    &["nachricht", "nachrichten", "meldung", "meldungen", "artikel", "article", "story", "stories", "news", "headline", "headlines"];

const STORY_INDEX: &[(&str, usize)] = &[
    ("erste", 0),
    ("ersten", 0),
    ("erster", 0),
    ("erstes", 0),
    ("first", 0),
    ("zweite", 1),
    ("zweiten", 1),
    ("zweiter", 1),
    ("zweites", 1),
    ("second", 1),
    ("dritte", 2),
    ("dritten", 2),
    ("dritter", 2),
    ("drittes", 2),
    ("third", 2),
];
const EN_ORDINAL: &[&str] = &["first", "second", "third"];

fn fold_words(text: &str) -> Vec<String> {
    let folded = text.to_lowercase().replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss");
    folded.split_whitespace().map(str::to_string).collect()
}

fn is_story_stop(word: &str) -> bool {
    READ_ALOUD.contains(&word) || STORY_STOP_EXTRA.contains(&word)
}

fn story_index_of(word: &str) -> Option<usize> {
    STORY_INDEX.iter().find(|(k, _)| *k == word).map(|(_, idx)| *idx)
}

/// The pack's own "want more on one of them?" line. Empty when the pack is unknown.
pub fn nudge(pack: &str) -> &'static str {
    LangId::from_code(pack).map_or("", |id| id.pack().chat.news.nudge)
}

/// The model already closed with a question, in whatever language it answered.
pub fn asked_for_more(text: &str) -> bool {
    let lowered = text.to_lowercase().replace('ß', "ss");
    let trimmed = lowered.trim_end_matches(TRAILING_QUOTES);
    if ASKED.iter().any(|hint| trimmed.contains(hint)) || trimmed.ends_with(QUESTION_END) {
        return true;
    }
    let last_sentence = trimmed.trim_end_matches('։').rsplit('։').next().unwrap_or("");
    last_sentence.contains('՞')
}

pub fn compose_speech(intro: &str, llm: &str, extra: &str, announced: bool) -> String {
    let mut parts = Vec::new();
    if !intro.trim().is_empty() && !announced {
        parts.push(intro.trim());
    }
    if !llm.trim().is_empty() {
        parts.push(llm.trim());
    }
    if !extra.trim().is_empty() {
        parts.push(extra.trim());
    }
    parts.join(" ")
}

pub fn spoken_headlines(titles: &[String]) -> String {
    titles.iter().map(|t| t.trim().trim_end_matches('.')).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(". ")
}

pub fn wants_read(text: &str) -> bool {
    fold_words(text).iter().any(|word| READ_STEM.contains(&word.as_str()))
}

fn story_pick_cued(words: &[String]) -> bool {
    words.iter().any(|w| STORY_CUES.contains(&w.as_str()) || READ_STEM.contains(&w.as_str()) || w.starts_with("letzt"))
}

fn needles(words: &[String]) -> Vec<String> {
    words
        .iter()
        .filter(|w| w.chars().count() >= 3 && !is_story_stop(w) && !LAST_STORY.contains(&w.as_str()) && story_index_of(w).is_none())
        .cloned()
        .collect()
}

fn story_parts(story: &Story) -> HashSet<String> {
    let mut parts = HashSet::new();
    for token in fold_words(&format!("{} {}", story.title, story.text)) {
        if token.contains('-') {
            for piece in token.split('-').filter(|p| !p.is_empty()) {
                parts.insert(piece.to_string());
            }
        }
        parts.insert(token);
    }
    parts
}

fn best_story<'a>(words: &[String], stories: &'a [Story]) -> Option<&'a Story> {
    let keys = needles(words);
    if keys.is_empty() {
        return None;
    }
    let mut best: Option<&Story> = None;
    let mut best_score = 0usize;
    for story in stories {
        let parts = story_parts(story);
        let score = keys.iter().filter(|w| parts.contains(*w)).count();
        if score > best_score {
            best = Some(story);
            best_score = score;
        }
    }
    if best_score == 0 || (best_score == 1 && keys.len() >= 2) {
        return None;
    }
    best
}

pub fn pick_story<'a>(text: &str, stories: &'a [Story], earlier: &str) -> Option<&'a Story> {
    if stories.is_empty() {
        return None;
    }
    let announced = &stories[..stories.len().min(BRIEFING_LIMIT)];
    let words = fold_words(text);
    if words.iter().any(|w| LAST_STORY.contains(&w.as_str())) && story_pick_cued(&words) {
        return announced.last();
    }
    for (word, idx) in STORY_INDEX {
        if words.iter().any(|w| w == word) && *idx < announced.len() {
            if EN_ORDINAL.contains(word) && !story_pick_cued(&words) {
                continue;
            }
            return Some(&announced[*idx]);
        }
    }
    if let Some(matched) = best_story(&words, stories) {
        return Some(matched);
    }
    if wants_read(text) {
        return best_story(&fold_words(earlier), stories);
    }
    None
}

pub fn story_query(text: &str) -> String {
    let mut words = Vec::new();
    let mut seen = HashSet::new();
    for word in needles(&fold_words(text)) {
        if seen.insert(word.clone()) {
            words.push(word);
        }
    }
    words.join(" ").chars().take(80).collect()
}

pub fn spoken_story(story: &Story, article: &str) -> String {
    let title = story.title.trim().trim_end_matches('.');
    let body = if !article.trim().is_empty() { article.trim() } else { story.text.trim() };
    if !title.is_empty() && !body.is_empty() {
        format!("{title}. {body}")
    } else if !title.is_empty() {
        title.to_string()
    } else {
        body.to_string()
    }
}

/// The stories whose headline or summary names every word of the topic.
pub fn about(stories: &[Story], topic: &str) -> Vec<Story> {
    let bare = bare_topic(topic).to_lowercase().replace('ß', "ss");
    let words: Vec<&str> = bare.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    stories
        .iter()
        .filter(|story| {
            let hay = format!("{} {}", story.title, story.text).to_lowercase().replace('ß', "ss");
            words.iter().all(|word| hay.contains(word))
        })
        .cloned()
        .collect()
}
