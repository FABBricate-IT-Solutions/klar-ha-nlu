//! Where the news briefing reads from: one feed per language pack, sections, topic search.

use crate::types::NewsFeed;
use std::collections::HashSet;
use url::Url;

pub const DEFAULT_FEED: &str = "https://feeds.bbci.co.uk/news/world/rss.xml";
pub const MAX_URL: usize = 2048;

const FEEDS: &[(&str, &str)] = &[
    ("de", "https://www.tagesschau.de/infoservices/alle-meldungen-100~rss2.xml"),
    ("de-CH", "https://www.tagesschau.de/infoservices/alle-meldungen-100~rss2.xml"),
    ("de-AT", "https://www.tagesschau.de/infoservices/alle-meldungen-100~rss2.xml"),
    ("en", "https://feeds.bbci.co.uk/news/world/rss.xml"),
    ("en-GB", "https://feeds.bbci.co.uk/news/world/rss.xml"),
    ("kw", "https://feeds.bbci.co.uk/news/rss.xml"),
    ("fr", "https://www.franceinfo.fr/titres.rss"),
    ("es", "https://feeds.bbci.co.uk/mundo/rss.xml"),
    ("pt-BR", "https://feeds.bbci.co.uk/portuguese/rss.xml"),
    ("ar", "https://feeds.bbci.co.uk/arabic/rss.xml"),
    ("fa", "https://feeds.bbci.co.uk/persian/rss.xml"),
    ("ur", "https://feeds.bbci.co.uk/urdu/rss.xml"),
    ("hi", "https://feeds.bbci.co.uk/hindi/rss.xml"),
    ("bn", "https://feeds.bbci.co.uk/bengali/rss.xml"),
    ("mr", "https://feeds.bbci.co.uk/marathi/rss.xml"),
    ("ne", "https://feeds.bbci.co.uk/nepali/rss.xml"),
    ("gu", "https://feeds.bbci.co.uk/gujarati/rss.xml"),
    ("pa", "https://feeds.bbci.co.uk/punjabi/rss.xml"),
    ("ta", "https://feeds.bbci.co.uk/tamil/rss.xml"),
    ("te", "https://feeds.bbci.co.uk/telugu/rss.xml"),
    ("kn", "https://www.prajavani.net/stories.rss"),
    ("sw", "https://feeds.bbci.co.uk/swahili/rss.xml"),
    ("ja", "https://www.nhk.or.jp/rss/news/cat0.xml"),
    ("zh-CN", "https://feeds.bbci.co.uk/zhongwen/simp/rss.xml"),
    ("zh-TW", "https://feeds.bbci.co.uk/zhongwen/trad/rss.xml"),
    ("zh-HK", "https://feeds.bbci.co.uk/zhongwen/trad/rss.xml"),
    ("th", "https://feeds.bbci.co.uk/thai/rss.xml"),
    ("da", "https://www.dr.dk/nyheder/service/feeds/allenyheder"),
    ("is", "https://www.ruv.is/rss/frettir"),
    ("ga", "https://www.rte.ie/feeds/rss/?index=/gaeilge/"),
    ("cy", "https://feeds.bbci.co.uk/cymrufyw/rss.xml"),
    ("eu", "https://www.eitb.eus/eu/rss/albisteak/"),
    ("gl", "https://www.nosdiario.gal/rss/"),
    ("lb", "https://www.rtl.lu/rss/headlines"),
    ("af", "https://maroelamedia.co.za/feed/"),
    ("hr", "https://www.index.hr/rss/vijesti"),
    ("hy", "https://hetq.am/hy/rss"),
    ("ka", "https://netgazeti.ge/feed/"),
    ("mn", "https://ikon.mn/rss"),
];

const EDITIONS: &[(&str, (&str, &str, &str))] = &[
    ("ar", ("ar", "EG", "EG:ar")),
    ("bg", ("bg", "BG", "BG:bg")),
    ("bn", ("bn", "BD", "BD:bn")),
    ("ca", ("ca-ES", "ES", "ES:ca")),
    ("cs", ("cs", "CZ", "CZ:cs")),
    ("de", ("de", "DE", "DE:de")),
    ("de-AT", ("de", "AT", "AT:de")),
    ("de-CH", ("de", "CH", "CH:de")),
    ("el", ("el", "GR", "GR:el")),
    ("en", ("en-US", "US", "US:en")),
    ("en-GB", ("en-GB", "GB", "GB:en")),
    ("es", ("es", "ES", "ES:es")),
    ("et", ("et-EE", "EE", "EE:et")),
    ("fi", ("fi-FI", "FI", "FI:fi")),
    ("fr", ("fr", "FR", "FR:fr")),
    ("gu", ("gu-IN", "IN", "IN:gu")),
    ("he", ("he", "IL", "IL:he")),
    ("hi", ("hi", "IN", "IN:hi")),
    ("hu", ("hu", "HU", "HU:hu")),
    ("id", ("id", "ID", "ID:id")),
    ("it", ("it", "IT", "IT:it")),
    ("ja", ("ja", "JP", "JP:ja")),
    ("ko", ("ko", "KR", "KR:ko")),
    ("lt", ("lt", "LT", "LT:lt")),
    ("lv", ("lv", "LV", "LV:lv")),
    ("ml", ("ml", "IN", "IN:ml")),
    ("mr", ("mr", "IN", "IN:mr")),
    ("ms", ("ms-MY", "MY", "MY:ms")),
    ("nb", ("no", "NO", "NO:no")),
    ("nl", ("nl", "NL", "NL:nl")),
    ("pa", ("pa-IN", "IN", "IN:pa")),
    ("pl", ("pl", "PL", "PL:pl")),
    ("pt", ("pt-PT", "PT", "PT:pt-150")),
    ("pt-BR", ("pt-BR", "BR", "BR:pt-419")),
    ("ro", ("ro", "RO", "RO:ro")),
    ("sk", ("sk", "SK", "SK:sk")),
    ("sl", ("sl", "SI", "SI:sl")),
    ("sr", ("sr", "RS", "RS:sr")),
    ("sv", ("sv", "SE", "SE:sv")),
    ("ta", ("ta", "IN", "IN:ta")),
    ("te", ("te", "IN", "IN:te")),
    ("th", ("th", "TH", "TH:th")),
    ("tr", ("tr", "TR", "TR:tr")),
    ("uk", ("uk", "UA", "UA:uk")),
    ("vi", ("vi", "VN", "VN:vi")),
    ("zh-CN", ("zh-CN", "CN", "CN:zh-Hans")),
    ("zh-TW", ("zh-TW", "TW", "TW:zh-Hant")),
    ("zh-HK", ("zh-HK", "HK", "HK:zh-Hant")),
];

const TOPICS: &[(&str, &str)] = &[
    ("sport", "sport"),
    ("sports", "sport"),
    ("fussball", "sport"),
    ("football", "sport"),
    ("soccer", "sport"),
    ("politik", "politik"),
    ("politics", "politik"),
    ("political", "politik"),
    ("wirtschaft", "wirtschaft"),
    ("business", "wirtschaft"),
    ("economy", "wirtschaft"),
    ("kultur", "kultur"),
    ("culture", "kultur"),
    ("wissenschaft", "wissenschaft"),
    ("science", "wissenschaft"),
    ("wissen", "wissenschaft"),
    ("lokal", "lokal"),
    ("local", "lokal"),
];

const SECTIONS: &[((&str, &str), &str)] = &[
    (("de", "sport"), "https://www.tagesschau.de/sport/index~rss2.xml"),
    (("de", "politik"), "https://www.tagesschau.de/inland/index~rss2.xml"),
    (("de", "wirtschaft"), "https://www.tagesschau.de/wirtschaft/index~rss2.xml"),
    (("de", "kultur"), "https://www.tagesschau.de/kultur/index~rss2.xml"),
    (("de", "wissenschaft"), "https://www.tagesschau.de/wissen/index~rss2.xml"),
    (("en", "sport"), "https://feeds.bbci.co.uk/sport/rss.xml"),
    (("en", "politik"), "https://feeds.bbci.co.uk/news/politics/rss.xml"),
    (("en", "wirtschaft"), "https://feeds.bbci.co.uk/news/business/rss.xml"),
    (("en", "kultur"), "https://feeds.bbci.co.uk/news/entertainment_and_arts/rss.xml"),
    (("en", "wissenschaft"), "https://feeds.bbci.co.uk/news/science_and_environment/rss.xml"),
];

pub(super) const READ_STEM: &[&str] = &["read", "aloud", "lese", "lies", "lesen", "lest", "les", "vorlesen", "vorlese", "vorliest"];
pub(super) const READ_ALOUD: &[&str] = &["read", "aloud", "lese", "lies", "lesen", "lest", "les", "vorlesen", "vorlese", "vorliest", "vor"];

fn casefold(text: &str) -> String {
    text.to_lowercase().replace('ß', "ss")
}

fn find_feed(code: &str) -> Option<&'static str> {
    FEEDS.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

fn find_edition(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    EDITIONS.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

pub fn feed_url(pack: &str) -> String {
    let base = pack.split('-').next().unwrap_or("");
    for code in [pack, base] {
        if let Some(url) = find_feed(code) {
            return url.to_string();
        }
        if let Some((hl, gl, ceid)) = find_edition(code) {
            return Url::parse_with_params("https://news.google.com/rss", &[("hl", hl), ("gl", gl), ("ceid", ceid)])
                .map(String::from)
                .unwrap_or_else(|_| DEFAULT_FEED.to_string());
        }
    }
    DEFAULT_FEED.to_string()
}

pub fn edition(pack: &str) -> Option<(&'static str, &'static str, &'static str)> {
    find_edition(pack).or_else(|| find_edition(pack.split('-').next().unwrap_or("")))
}

pub fn topic_key(topic: &str) -> &'static str {
    let folded = casefold(topic);
    let Some(first) = folded.split_whitespace().next() else {
        return "";
    };
    TOPICS.iter().find(|(k, _)| *k == first).map_or("", |(_, v)| *v)
}

pub fn section_feed(pack: &str, topic: &str) -> &'static str {
    let key = topic_key(topic);
    if key.is_empty() {
        return "";
    }
    let lowered = pack.to_ascii_lowercase();
    let lang = if lowered.starts_with("de") {
        "de"
    } else if lowered.starts_with("en") {
        "en"
    } else {
        pack.split('-').next().unwrap_or("")
    };
    SECTIONS.iter().find(|((l, k), _)| *l == lang && *k == key).map_or("", |(_, v)| *v)
}

pub fn search_url(pack: &str, topic: &str) -> String {
    let raw = if pack.trim().is_empty() { "en" } else { pack.trim() };
    let lang_owned = raw.split('-').next().unwrap_or("en").to_ascii_lowercase();
    let lang = if lang_owned.is_empty() { "en" } else { lang_owned.as_str() };
    let fallback_ceid = format!("US:{lang}");
    let (hl, gl, ceid) = edition(raw).unwrap_or((lang, "US", fallback_ceid.as_str()));
    let query: String = topic.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    Url::parse_with_params("https://news.google.com/rss/search", &[("q", query.as_str()), ("hl", hl), ("gl", gl), ("ceid", ceid)])
        .map(String::from)
        .unwrap_or_else(|_| "https://news.google.com/rss/search".to_string())
}

fn host_ok(host: &str) -> bool {
    if host.starts_with('[') {
        return host.contains(']');
    }
    let name = host.split(':').next().unwrap_or("");
    name.eq_ignore_ascii_case("localhost") || name.contains('.')
}

pub fn http_url(url: &str) -> String {
    let text = url.trim();
    if text.len() > MAX_URL || !(text.starts_with("http://") || text.starts_with("https://")) {
        return String::new();
    }
    let Some((_, rest)) = text.split_once("://") else {
        return String::new();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains('@') || !host_ok(host) {
        return String::new();
    }
    text.to_string()
}

pub fn custom_feed(pack: &str, feeds: &[NewsFeed]) -> String {
    for item in feeds {
        if item.pack != pack {
            continue;
        }
        let url = http_url(&item.url);
        if !url.is_empty() {
            return url;
        }
    }
    String::new()
}

pub fn bare_topic(topic: &str) -> String {
    topic.split_whitespace().filter(|word| !READ_ALOUD.contains(&casefold(word).as_str())).collect::<Vec<_>>().join(" ")
}

pub fn choose_feed(pack: &str, topic: &str, feeds: &[NewsFeed]) -> (&'static str, String) {
    let topic = bare_topic(topic);
    if !topic.trim().is_empty() {
        let section = section_feed(pack, &topic);
        if !section.is_empty() {
            return ("section", section.to_string());
        }
        return ("search", search_url(pack, &topic));
    }
    let custom = custom_feed(pack, feeds);
    if !custom.is_empty() {
        return ("custom", custom);
    }
    ("builtin", feed_url(pack))
}

pub fn story_feed_urls(pack: &str, topic: &str, feeds: &[NewsFeed], reader_urls: &[String]) -> Vec<String> {
    let mut urls = Vec::new();
    let mut seen = HashSet::new();
    for raw in reader_urls {
        let url = http_url(raw);
        if !url.is_empty() && seen.insert(url.clone()) {
            urls.push(url);
        }
    }
    let (_, url) = choose_feed(pack, topic, feeds);
    if !url.is_empty() && seen.insert(url.clone()) {
        urls.push(url);
    }
    urls
}
