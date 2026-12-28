//! Fetch headlines, pick stories and stitch the news-briefing reply.
//!
//! Feeds live in `feeds.rs`, RSS/Atom/HTML parsing in `parse.rs`, Google News
//! URL decoding in `google.rs`, HTTP transport/caches in `fetch.rs`, and story
//! picking / speech composition in `pick.rs`.

pub mod article;
pub mod feeds;
mod fetch;
pub mod google;
pub mod parse;
pub mod pick;

pub use article::{article_body_from_html, MAX_HTML_CHARS};
pub use feeds::{
    bare_topic, choose_feed, custom_feed, edition, feed_url, http_url, search_url, section_feed, story_feed_urls, topic_key, DEFAULT_FEED,
};
pub use fetch::MAX_FETCH_BYTES;
pub use google::{google_article_id, google_batch_body, google_decoded_url, google_params_url, google_signature};
pub use parse::{headlines_from_xml, stories_from_xml, Story};
pub use pick::{
    about, asked_for_more, compose_speech, nudge, pick_story, spoken_headlines, spoken_story, story_query, wants_read, BRIEFING_LIMIT,
};

use crate::types::NewsFeed;
use fetch::{fetch_raw, post_form, shared_article_cache, ArticleCache, BROWSER_UA};
use google::GOOGLE_BATCH;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::future::Future;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum NewsPrepareOut {
    Read { speech: String },
    Briefing { kind: String, headlines: Vec<String>, topic: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewsComposeOut {
    pub speech: String,
}

fn take_titles(titles: &mut Vec<String>, seen: &mut HashSet<String>, items: &[String]) {
    for item in items {
        let text = item.trim();
        if text.is_empty() || seen.contains(text) || titles.len() >= BRIEFING_LIMIT {
            continue;
        }
        seen.insert(text.to_string());
        titles.push(text.to_string());
    }
}

fn add_stories(stories: &mut Vec<Story>, seen: &mut HashSet<String>, found: Vec<Story>) {
    for story in found {
        if story.title.is_empty() || seen.contains(&story.title) {
            continue;
        }
        if stories.len() >= 30 {
            return;
        }
        seen.insert(story.title.clone());
        stories.push(story);
    }
}

async fn own_topic_stories<F, Fut>(pack: &str, topic: &str, feeds: &[NewsFeed], fetch: &F) -> Vec<Story>
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
{
    if edition(pack).is_some() || bare_topic(topic).is_empty() || !section_feed(pack, topic).is_empty() {
        return Vec::new();
    }
    let custom = custom_feed(pack, feeds);
    let url = if custom.is_empty() { feed_url(pack) } else { custom };
    let raw = fetch(url, 4, String::new()).await;
    about(&stories_from_xml(&raw, 40), topic)
}

pub async fn collect_stories_with<F, Fut>(pack: &str, topic: &str, feeds: &[NewsFeed], reader_urls: &[String], fetch: &F) -> Vec<Story>
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
{
    let mut stories = Vec::new();
    let mut seen = HashSet::new();
    add_stories(&mut stories, &mut seen, own_topic_stories(pack, topic, feeds, fetch).await);
    if stories.is_empty() {
        for url in story_feed_urls(pack, topic, feeds, reader_urls) {
            let raw = fetch(url, 4, String::new()).await;
            add_stories(&mut stories, &mut seen, stories_from_xml(&raw, 20));
        }
    }
    for url in fallback_urls(pack) {
        if !stories.is_empty() {
            break;
        }
        let raw = fetch(url, 4, String::new()).await;
        add_stories(&mut stories, &mut seen, stories_from_xml(&raw, 20));
    }
    stories
}

pub async fn collect_headlines_with<F, Fut>(
    pack: &str,
    topic: &str,
    feeds: &[NewsFeed],
    reader_titles: &[String],
    reader_urls: &[String],
    fetch: &F,
) -> Vec<String>
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
{
    let mut titles = Vec::new();
    let mut seen = HashSet::new();
    take_titles(&mut titles, &mut seen, reader_titles);
    if reader_titles.is_empty() {
        for url in reader_urls {
            if titles.len() >= BRIEFING_LIMIT {
                break;
            }
            let raw = fetch(url.clone(), 4, String::new()).await;
            take_titles(&mut titles, &mut seen, &headlines_from_xml(&raw, BRIEFING_LIMIT));
        }
    }
    if titles.len() < BRIEFING_LIMIT {
        let own = own_topic_stories(pack, topic, feeds, fetch).await;
        if !own.is_empty() {
            let own_titles: Vec<String> = own.into_iter().map(|s| s.title).collect();
            take_titles(&mut titles, &mut seen, &own_titles);
        } else {
            let (_, url) = choose_feed(pack, topic, feeds);
            let raw = fetch(url, 4, String::new()).await;
            take_titles(&mut titles, &mut seen, &headlines_from_xml(&raw, BRIEFING_LIMIT));
        }
    }
    for url in fallback_urls(pack) {
        if !titles.is_empty() {
            break;
        }
        let raw = fetch(url, 4, String::new()).await;
        take_titles(&mut titles, &mut seen, &headlines_from_xml(&raw, BRIEFING_LIMIT));
    }
    titles
}

fn fallback_urls(pack: &str) -> Vec<String> {
    let first = feed_url(pack);
    if first == DEFAULT_FEED {
        vec![first]
    } else {
        vec![first, DEFAULT_FEED.to_string()]
    }
}

async fn resolve_story_with<F, Fut>(
    pack: &str,
    topic: &str,
    feeds: &[NewsFeed],
    reader_urls: &[String],
    utterance: &str,
    earlier: &str,
    fetch: &F,
) -> Option<Story>
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
{
    let stories = collect_stories_with(pack, topic, feeds, reader_urls, fetch).await;
    if let Some(story) = pick_story(utterance, &stories, earlier) {
        return Some(story.clone());
    }
    let query = {
        let direct = story_query(utterance);
        if !direct.is_empty() {
            direct
        } else if wants_read(utterance) {
            story_query(earlier)
        } else {
            String::new()
        }
    };
    if query.is_empty() {
        return None;
    }
    let raw = fetch(search_url(pack, &query), 4, String::new()).await;
    let found = stories_from_xml(&raw, 8);
    pick_story(&query, &found, "").cloned()
}

async fn resolve_article_url_with<F, Fut, P, PFut>(url: &str, fetch: &F, post: &P) -> String
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
    P: Fn(String, String, u64) -> PFut,
    PFut: Future<Output = String>,
{
    let art_id = google_article_id(url);
    if art_id.is_empty() {
        return url.to_string();
    }
    let page = fetch(google_params_url(url, &art_id), 8, BROWSER_UA.to_string()).await;
    let Some((signature, timestamp)) = google_signature(&page) else {
        return String::new();
    };
    let raw = post(GOOGLE_BATCH.to_string(), google_batch_body(&art_id, &timestamp, &signature), 8).await;
    google_decoded_url(&raw)
}

async fn load_article_with<F, Fut, P, PFut>(url: &str, cache: &Mutex<ArticleCache>, fetch: &F, post: &P) -> String
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
    P: Fn(String, String, u64) -> PFut,
    PFut: Future<Output = String>,
{
    let target = resolve_article_url_with(url, fetch, post).await;
    let clean = http_url(&target);
    if clean.is_empty() {
        return String::new();
    }
    if let Some(hit) = cache.lock().get(&clean) {
        return hit;
    }
    let raw = fetch(clean.clone(), 8, String::new()).await;
    if raw.is_empty() {
        return String::new();
    }
    let body = article_body_from_html(&raw);
    cache.lock().put(clean, body.clone());
    body
}

#[derive(Debug, Clone)]
pub struct PrepareInput<'a> {
    pub pack: &'a str,
    pub utterance: &'a str,
    pub earlier: &'a str,
    pub intro: &'a str,
    pub topic: &'a str,
    pub feeds: &'a [NewsFeed],
    pub reader_titles: &'a [String],
    pub reader_urls: &'a [String],
}

async fn prepare_briefing_with<F, Fut, P, PFut>(
    input: PrepareInput<'_>,
    article_cache: &Mutex<ArticleCache>,
    fetch: &F,
    post: &P,
) -> NewsPrepareOut
where
    F: Fn(String, u64, String) -> Fut,
    Fut: Future<Output = String>,
    P: Fn(String, String, u64) -> PFut,
    PFut: Future<Output = String>,
{
    if wants_read(input.utterance) {
        if let Some(story) = resolve_story_with(input.pack, "", input.feeds, input.reader_urls, input.utterance, input.earlier, fetch).await
        {
            let article = load_article_with(&story.link, article_cache, fetch, post).await;
            return NewsPrepareOut::Read { speech: spoken_story(&story, &article) };
        }
    }
    let clean_topic = bare_topic(input.topic);
    if !input.intro.trim().is_empty() {
        let headlines = collect_headlines_with(input.pack, input.topic, input.feeds, input.reader_titles, input.reader_urls, fetch).await;
        return NewsPrepareOut::Briefing { kind: "news".to_string(), headlines, topic: clean_topic };
    }
    let stories = collect_stories_with(input.pack, input.topic, input.feeds, input.reader_urls, fetch).await;
    let headlines = if let Some(matched) = pick_story(input.utterance, &stories, "") {
        vec![spoken_story(matched, "").chars().take(600).collect()]
    } else {
        let mut items: Vec<String> = stories
            .iter()
            .take(BRIEFING_LIMIT)
            .filter(|s| !s.title.is_empty())
            .map(|s| spoken_story(s, "").chars().take(300).collect())
            .collect();
        if items.is_empty() {
            items = collect_headlines_with(input.pack, input.topic, input.feeds, input.reader_titles, input.reader_urls, fetch).await;
        }
        items
    };
    NewsPrepareOut::Briefing { kind: "news_follow".to_string(), headlines, topic: clean_topic }
}

pub async fn prepare_briefing(input: PrepareInput<'_>) -> NewsPrepareOut {
    prepare_briefing_with(
        input,
        shared_article_cache(),
        &|url, timeout, ua| async move { fetch_raw(&url, timeout, &ua).await },
        &|url, body, timeout| async move { post_form(&url, &body, timeout).await },
    )
    .await
}

pub fn compose_briefing(pack: &str, intro: &str, llm: &str, headlines: &[String]) -> NewsComposeOut {
    let body = if !llm.trim().is_empty() {
        llm.to_string()
    } else if !headlines.is_empty() {
        spoken_headlines(headlines)
    } else {
        String::new()
    };
    let extra = if !intro.trim().is_empty() && !asked_for_more(&body) { nudge(pack) } else { "" };
    let speech = compose_speech(intro, &body, extra, false);
    NewsComposeOut { speech: if speech.is_empty() { intro.to_string() } else { speech } }
}

#[cfg(test)]
mod tests;
