use super::*;
use crate::lang::LangId;
use std::collections::{HashMap, HashSet};
use url::Url;

const RSS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>Feed</title>
    <item><title>Erste Meldung</title></item>
    <item><title>Zweite Meldung</title></item>
    <item><title>Dritte Meldung</title></item>
  </channel>
</rss>"#;

fn query_map(raw_url: &str) -> HashMap<String, String> {
    Url::parse(raw_url).unwrap().query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect()
}

#[test]
fn headlines_from_rss_and_bad_xml() {
    assert_eq!(headlines_from_xml(RSS, 2), vec!["Erste Meldung", "Zweite Meldung"]);
    assert!(headlines_from_xml("", 5).is_empty());
    assert!(headlines_from_xml("<not>xml", 5).is_empty());
}

#[test]
fn asked_for_more_covers_all_scripts() {
    assert!(asked_for_more("Möchtest du zu einer mehr erfahren?"));
    assert!(asked_for_more("Möchten Sie mehr über eine dieser Meldungen erfahren?"));
    assert!(asked_for_more("Would you like to hear more?"));
    assert!(!asked_for_more("Hier die drei wichtigsten Meldungen."));
    for closing in [
        "Tre nyheter i dag. Vill du höra mer om någon?",
        "ثلاثة أخبار. هل تريد المزيد؟",
        "Τρεις ειδήσεις. Θέλεις περισσότερα για κάποια;",
        "三条新闻。想听哪一条？",
        "Kolme uutista. \"Haluatko kuulla lisää?\"",
        "Երեք լուր։ Ուզո՞ւմ ես ավելին։",
    ] {
        assert!(asked_for_more(closing), "{closing}");
    }
    assert!(!asked_for_more("Vad hände? Tre skolor stängdes i dag."));
    assert!(!asked_for_more("Tre nyheter i dag."));
    assert!(!asked_for_more("Ի՞նչ եղավ։ Երեք դպրոց փակվեց։"));
}

#[test]
fn compose_keeps_intro_until_announced() {
    let spoken = compose_speech("Intro.", "LLM-Text.", "Nachhaken?", false);
    assert!(spoken.contains("Intro."));
    assert!(spoken.contains("LLM-Text."));
    assert!(spoken.contains("Nachhaken?"));
    assert_eq!(compose_speech("Intro.", "LLM-Text.", "", true), "LLM-Text.");
}

#[test]
fn unknown_pack_uses_english_feed_not_german() {
    assert!(!feed_url("ja").contains("tagesschau"));
    assert_eq!(feed_url("xx"), feed_url("en"));
    assert!(!nudge("ja").contains("Möchtest"));
}

#[test]
fn non_latin_packs_do_not_fall_back_to_german() {
    assert!(feed_url("de").contains("tagesschau"));
    for code in ["ja", "hi", "zh-CN", "sw"] {
        assert!(!feed_url(code).contains("tagesschau"), "{code}");
    }
    assert!(feed_url("sw").contains("swahili"));
    assert!(!nudge("ja").contains("Möchtest"));
    assert!(!nudge("hi").contains("Möchtest"));
    assert!(nudge("ja").chars().any(|c| c.is_alphabetic() && !c.is_ascii()));
    assert!(asked_for_more("もっと詳しく"));
    assert!(asked_for_more("想了解详情"));
}

#[test]
fn every_pack_reads_and_asks_in_its_own_language() {
    let packs = LangId::all();
    assert_eq!(packs.len(), 67);
    let english: HashSet<String> = [feed_url("en"), feed_url("en-GB"), feed_url("kw")].into_iter().collect();
    for id in packs {
        let pack = id.code();
        assert!(!nudge(pack).trim().is_empty(), "{pack} has no nudge");
        let url = feed_url(pack);
        assert!(url.starts_with("https://"), "{pack}");
        if !matches!(pack, "en" | "en-GB" | "kw") {
            assert!(!english.contains(&url), "{pack} reads the English feed");
        }
        if !pack.starts_with("de") {
            assert!(!url.contains("tagesschau"), "{pack}");
            assert_ne!(nudge(pack), nudge("de"), "{pack}");
        }
    }
    assert_eq!(nudge("xx"), "");
    assert!(nudge("sv").contains("höra"));
    for (pack, hl, ceid) in [("it", "it", "IT:it"), ("nb", "no", "NO:no"), ("pt", "pt-PT", "PT:pt-150"), ("sr-Latn", "sr", "RS:sr")] {
        let q = query_map(&feed_url(pack));
        assert_eq!((q["hl"].as_str(), q["ceid"].as_str()), (hl, ceid), "{pack}");
    }
    assert!(feed_url("fa").contains("persian"));
    assert!(feed_url("mr").contains("marathi"));
}

#[test]
fn topic_search_uses_the_edition_of_the_pack() {
    for (pack, hl, gl, ceid) in [
        ("sv", "sv", "SE", "SE:sv"),
        ("zh-CN", "zh-CN", "CN", "CN:zh-Hans"),
        ("pt-BR", "pt-BR", "BR", "BR:pt-419"),
        ("de-AT", "de", "AT", "AT:de"),
        ("is", "is", "US", "US:is"),
    ] {
        let q = query_map(&search_url(pack, "tesla"));
        assert_eq!((q["q"].as_str(), q["hl"].as_str(), q["gl"].as_str(), q["ceid"].as_str()), ("tesla", hl, gl, ceid), "{pack}");
    }
}

#[test]
fn packs_without_an_edition_search_their_own_feed() {
    let stories = vec![
        Story { title: "Tesla innkallar bíla".into(), text: "Um 100 þúsund bílar.".into(), link: String::new() },
        Story { title: "Veðrið í dag".into(), text: "Rigning.".into(), link: String::new() },
    ];
    let matched: Vec<String> = about(&stories, "tesla").into_iter().map(|s| s.title).collect();
    assert_eq!(matched, vec!["Tesla innkallar bíla"]);
    assert!(about(&stories, "fótbolti").is_empty());
    assert!(about(&stories, "").is_empty());
}

#[test]
fn google_titles_lose_the_publisher() {
    let raw = r#"<rss><channel>
      <item><title>Tesla återkallar bilar - Aftonbladet</title>
        <description>&lt;a href="https://a.se/1"&gt;Tesla återkallar bilar&lt;/a&gt;&amp;nbsp;&lt;font&gt;Aftonbladet&lt;/font&gt;</description>
        <source url="https://a.se">Aftonbladet</source></item>
      <item><title>Regn - och mer regn</title><description>Hela veckan.</description></item>
    </channel></rss>"#;
    assert_eq!(headlines_from_xml(raw, 5), vec!["Tesla återkallar bilar", "Regn - och mer regn"]);
    let stories = stories_from_xml(raw, 5);
    assert_eq!(spoken_story(&stories[0], ""), "Tesla återkallar bilar");
    assert_eq!(spoken_story(&stories[1], ""), "Regn - och mer regn. Hela veckan.");
}

#[test]
fn custom_feed_replaces_only_that_language() {
    let feeds = vec![NewsFeed { pack: "de".into(), url: "https://example.com/de.xml".into() }];
    assert_eq!(choose_feed("de", "", &feeds), ("custom", "https://example.com/de.xml".to_string()));
    let (kind, url) = choose_feed("en", "", &feeds);
    assert_eq!(kind, "builtin");
    assert!(url.contains("bbci"));
    assert_eq!(custom_feed("de", &[NewsFeed { pack: "de".into(), url: "https://user:pass@example.com/a.xml".into() }]), "");
    assert_eq!(custom_feed("de", &[NewsFeed { pack: "de".into(), url: "https://e".into() }]), "");
    assert_eq!(custom_feed("de", &[NewsFeed { pack: "de".into(), url: "http://localhost/rss".into() }]), "http://localhost/rss");
}

#[test]
fn topic_section_search_story_picking_and_html_extraction() {
    let (kind, url) = choose_feed("de", "sport", &[]);
    assert_eq!(kind, "section");
    assert!(url.contains("tagesschau.de/sport"));
    assert_eq!(choose_feed("de-AT", "Sport", &[]).0, "section");
    let (kind, url) = choose_feed("de", "berlin", &[]);
    assert_eq!(kind, "search");
    assert!(url.contains("news.google.com/rss/search"));
    assert!(url.contains("q=berlin"));
    assert!(url.contains("hl=de"));
    assert_eq!(bare_topic("lese vor"), "");
    assert_eq!(bare_topic("lese sport vor"), "sport");
    assert_eq!(choose_feed("de", "lese vor", &[]).0, "builtin");

    let described = r#"<?xml version="1.0" encoding="UTF-8"?>
    <rss><channel>
      <item><title>Erste Meldung</title><description>Text eins.</description></item>
      <item><title>Hubig prüft das AfD-Verbotsverfahren</title><description>Die E-Mails werden untersucht.</description></item>
      <item><title>Letzte Meldung</title><description>&lt;p&gt;Dürre-Übung.&lt;/p&gt;</description></item>
    </channel></rss>"#;
    let stories = stories_from_xml(described, 5);
    assert_eq!(stories[2].text, "Dürre-Übung.");
    assert_eq!(pick_story("lese die letzte nachricht vor", &stories, "").unwrap().title, "Letzte Meldung");
    assert_eq!(pick_story("ja ueber das afd verbotsverfahren", &stories, "").unwrap().title, "Hubig prüft das AfD-Verbotsverfahren");
    assert!(pick_story("lese nachrichten vor", &stories, "").is_none());
    assert!(spoken_story(&stories[1], "").contains("E-Mails"));

    let page = r#"<html><script type="application/ld+json">{"@type":"NewsArticle","articleBody":"Erster Absatz. Zweiter Absatz der ganzen Meldung."}</script></html>"#;
    assert_eq!(article_body_from_html(page), "Erster Absatz. Zweiter Absatz der ganzen Meldung.");

    let bbc = r#"<html><script data-rh="true" type="application/ld+json">{"@type":"ReportageNewsArticle","description":"Kurz."}</script>
    <article><p>In the aftermath of the vote the president elevated his adviser to chief of staff and prepared for a fight with Congress.</p>
    <p>Follow the twists of this term with the newsletter.</p>
    <p>On Friday he installed a partisan firebrand and signaled that compromise with the new majority was off the table.</p></article></html>"#;
    let body = article_body_from_html(bbc);
    assert!(body.contains("chief of staff"));
    assert!(body.contains("firebrand"));
    assert!(!body.contains("newsletter"));

    let embedded = r#"<rss xmlns:content="http://purl.org/rss/1.0/modules/content/"><channel><item><title>Lang</title><description>Kurz.</description><content:encoded><![CDATA[<p>Das ist der volle Text der Meldung mit genug Länge für den Vorlese-Pfad und noch einem zweiten Satz.</p>]]></content:encoded></item></channel></rss>"#;
    assert!(stories_from_xml(embedded, 5)[0].text.contains("volle Text"));

    let google = "https://news.google.com/rss/articles/CBMiabc?oc=5";
    assert_eq!(google_article_id(google), "CBMiabc");
    assert_eq!(google_article_id("https://www.bbc.co.uk/news/articles/abc"), "");
    let signed = r#"<div data-n-a-sg="sig-1" data-n-a-ts="1700000000000"></div>"#;
    assert_eq!(google_signature(signed), Some(("sig-1".to_string(), "1700000000000".to_string())));
    let decoded = r#"[["wrb.fr","Fbv4je","[\"garturlres\",\"https://www.tagesspiegel.de/berlin/live.html\",1]"]]"#;
    assert_eq!(google_decoded_url(decoded), "https://www.tagesspiegel.de/berlin/live.html");
    assert!(spoken_story(&stories[1], &article_body_from_html(page)).contains("ganzen Meldung"));
    assert_eq!(
        pick_story("lesen sie vor", &stories, "ja ueber das afd verbotsverfahren").unwrap().title,
        "Hubig prüft das AfD-Verbotsverfahren"
    );

    let named = vec![
        Story {
            title: "Ilse Aigner im Porträt".into(),
            text: "Sie spricht über Krisen und wird bald Staatsoberhaupt.".into(),
            link: String::new(),
        },
        Story {
            title: "Digitaler Neustart der Kreisverwaltung OSL".into(),
            text: "Die Kreisverwaltung startet ihre Verwaltung neu.".into(),
            link: String::new(),
        },
        Story {
            title: "Eine andere Sicherheitslücke".into(), text: "Experten warnen vor einer alten Lücke.".into(), link: String::new()
        },
    ];
    assert_eq!(
        pick_story("kannst du mir den artikel ueber den neustart der kreisverwaltung osl vorlesen", &named, "").unwrap().title,
        "Digitaler Neustart der Kreisverwaltung OSL"
    );
    assert!(pick_story("kannst du mir den artikel darueber vorlesen", &named, "").is_none());
    assert_eq!(pick_story("lese die nachricht ueber die sicherheitsluecke vor", &named, "").unwrap().title, "Eine andere Sicherheitslücke");
    assert!(pick_story("lese die nachricht ueber die sicherheitsluecke phptoshell vor", &named[2..3], "").is_none());
    assert_eq!(story_query("lese mir die nachricht ueber den neustart der kreisverwaltung osl vor"), "neustart kreisverwaltung osl");

    let schools = vec![
        Story { title: "Drohmails gegen Schulen".into(), text: "Die Polizei vermutet Destabilisierung.".into(), link: String::new() },
        Story { title: "DAX fällt zurück".into(), text: "Tech-Aktien sinken.".into(), link: String::new() },
    ];
    assert_eq!(pick_story("zu den schulen bitte mehr", &schools, "").unwrap().title, "Drohmails gegen Schulen");
    assert_eq!(story_query("gib mir dazu alle aktuellen nachrichten"), "");

    let urls = story_feed_urls("de", "", &[], &["https://example.com/mine.xml".into()]);
    assert_eq!(urls[0], "https://example.com/mine.xml");
    assert!(urls[1].contains("tagesschau"));

    let (kind, url) = choose_feed("de", "lese sport vor", &[]);
    assert_eq!(kind, "section");
    assert!(url.contains("tagesschau.de/sport"));
}

#[test]
fn spoken_titles_entities_atom_google_url_and_caps() {
    assert_eq!(spoken_headlines(&["Erste Meldung".into(), "Zweite.".into()]), "Erste Meldung. Zweite");
    let spoken = compose_speech("Intro.", &spoken_headlines(&["Eine Meldung".into()]), "Mehr?", false);
    assert!(spoken.contains("Intro.") && spoken.contains("Eine Meldung") && spoken.contains("Mehr?"));

    let rss = r#"<?xml version="1.0"?><rss><channel>
      <item><title><![CDATA[Trump &amp; Xi: &#8220;Deal&#8221; reached]]></title>
        <link>https://example.com/a</link>
        <description>&lt;p&gt;Body &amp;amp; more&lt;/p&gt;</description></item>
    </channel></rss>"#;
    assert_eq!(headlines_from_xml(rss, 5), vec!["Trump & Xi: \u{201c}Deal\u{201d} reached"]);

    let atom = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom">
      <entry><title>Story</title>
        <link rel="replies" type="application/atom+xml" href="https://blog.example/feeds/1/comments/default"/>
        <link rel="alternate" type="text/html" href="https://blog.example/2026/11/story.html"/>
        <summary>short</summary></entry></feed>"#;
    assert_eq!(stories_from_xml(atom, 5)[0].link, "https://blog.example/2026/11/story.html");

    let google = "https://news.google.com/rss/articles/\
        CBMiogFBVV95cUxQdWpXY2ZfU3hZT1pCQ0xQb2FfS1pXZ2xqR0pSbm9lS1dYZ3R4N2x0bV9qQnFtV1Bf\
        N3hLMk1yZDR0c1lZb0tQc2ZxX3VmVU5sTjZfWGNvaHZBb0lCQ3NhT2s2bEVTcG5xbUF4cWZnT2NZT1pC\
        SWxKZ0ZJRl9pUGxxVUpaNU1sV2xFc1ZCWXJDVlBYZ1k0T2c?oc=5";
    assert!(google.len() > 200);
    assert!(!http_url(google).is_empty());
    assert!(!wants_read("was gibt es neues vor ort"));

    let five: Vec<Story> = (1..=5).map(|i| Story { title: format!("Story {i}"), text: String::new(), link: String::new() }).collect();
    assert!(pick_story("wait a second", &five, "").is_none());
    assert!(pick_story("tell me more about the last election", &five, "").is_none());
    assert_eq!(pick_story("lese die zweite nachricht vor", &five, "").unwrap().title, "Story 2");

    let mut long_html = String::from("<article>");
    for i in 0..400 {
        long_html.push_str("<p>");
        for _ in 0..6 {
            long_html.push_str("Satz mit einigen Woertern. ");
        }
        long_html.push_str(&format!("{i}</p>"));
    }
    long_html.push_str("</article>");
    assert!(long_html.len() > 60_000);
    assert!(article_body_from_html(&long_html).chars().count() <= 12_000);
    const { assert!(MAX_FETCH_BYTES <= 256 * 1024) };
}

#[tokio::test]
async fn prepare_briefing_handles_read_intro_and_followup() {
    let cache = Mutex::new(ArticleCache::default());
    let fetch = |url: String, _timeout: u64, _ua: String| async move {
        if url.contains("article-1") {
            r#"<html><script type="application/ld+json">{"@type":"NewsArticle","articleBody":"Voller Artikeltext aus der Quelle."}</script></html>"#
                .to_string()
        } else {
            r#"<rss><channel>
                <item><title>Erste Meldung</title><description>Kurztext eins.</description><link>https://example.com/article-1</link></item>
                <item><title>Zweite Meldung</title><description>Kurztext zwei.</description></item>
            </channel></rss>"#
                .to_string()
        }
    };
    let post = |_url: String, _body: String, _timeout: u64| async move { String::new() };

    let read_out = prepare_briefing_with(
        PrepareInput {
            pack: "de",
            utterance: "lese die erste nachricht vor",
            earlier: "",
            intro: "",
            topic: "",
            feeds: &[],
            reader_titles: &[],
            reader_urls: &[],
        },
        &cache,
        &fetch,
        &post,
    )
    .await;
    assert_eq!(read_out, NewsPrepareOut::Read { speech: "Erste Meldung. Voller Artikeltext aus der Quelle.".into() });

    let briefing_out = prepare_briefing_with(
        PrepareInput {
            pack: "de",
            utterance: "was gibt es neues",
            earlier: "",
            intro: "Hier sind die Nachrichten.",
            topic: "",
            feeds: &[],
            reader_titles: &[],
            reader_urls: &[],
        },
        &cache,
        &fetch,
        &post,
    )
    .await;
    assert_eq!(
        briefing_out,
        NewsPrepareOut::Briefing {
            kind: "news".into(),
            headlines: vec!["Erste Meldung".into(), "Zweite Meldung".into()],
            topic: String::new(),
        }
    );

    let composed = compose_briefing("de", "Hier sind die Nachrichten.", "", &["Erste Meldung".into()]);
    assert!(composed.speech.starts_with("Hier sind die Nachrichten."));
    assert!(composed.speech.contains("Erste Meldung"));
    assert!(composed.speech.contains(nudge("de")));
}
