use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

const SOURCE: &str = "Präsident der Vereinigten Staaten. Der Amtsinhaber ist Donald Trump.";

#[test]
fn query_uses_the_question() {
    assert_eq!(lookup_query("  Wer   ist der Präsident der USA? "), "Wer ist der Präsident der USA?");
    assert_eq!(wiki_lang("de-AT"), "de");
    assert_eq!(wiki_lang("1234"), "en");
    let url = search_url("de", "Wer ist der Präsident der USA");
    assert!(url.starts_with("https://de.wikipedia.org/w/api.php?"), "{url}");
    assert!(url.contains("Pr%C3%A4sident"), "{url}");
    assert!(url.contains("srlimit=5"), "{url}");
    assert!(extract_url("en", "President of the United States").starts_with("https://en.wikipedia.org/"));
}

#[test]
fn parsers_keep_the_intro() {
    let title = search_title(&json!({"query": {"search": [{"title": "Präsident der Vereinigten Staaten"}]}}), "");
    assert_eq!(title, "Präsident der Vereinigten Staaten");
    let skipped =
        search_title(&json!({"query": {"search": [{"title": "Liste der Präsidenten der Vereinigten Staaten"}, {"title": title}]}}), "");
    assert_eq!(skipped, title);
    assert_eq!(search_title(&json!({"query": {"search": []}}), ""), "");
    let intro = intro_text(&json!({"query": {"pages": {"1": {"extract": "Der Amtsinhaber ist Donald Trump."}}}}));
    assert!(intro.contains("Donald Trump"), "{intro}");
    assert_eq!(intro_text(&json!({"query": {"pages": {"-1": {"missing": ""}}}})), "");
}

#[test]
fn ungrounded_or_echoed_answers_are_rejected() {
    let asked = "Wer ist der Präsident der USA";
    assert!(echoes_question(asked, "Wer ist der Präsident der USA?"));
    assert!(!grounded(asked, "Wer ist der Präsident der USA?", SOURCE));
    assert!(!grounded(asked, "Der Präsident ist Joe Biden.", SOURCE));
    assert!(grounded(asked, "Der Amtsinhaber ist Donald Trump.", SOURCE));
    assert!(!grounded("Wie viele Einwohner hat Deutschland?", "Deutschland hat 99 Millionen Einwohner.", "etwa 83 Millionen"));

    let ok = ground_reply(asked, "Der Amtsinhaber ist Donald Trump.", &[SOURCE.into()]);
    assert!(ok.grounded);
    assert_eq!(ok.speech, "Der Amtsinhaber ist Donald Trump.");

    let bad = ground_reply(asked, "Der Präsident ist Joe Biden.", &[SOURCE.into()]);
    assert!(!bad.grounded);
    assert_eq!(bad.speech, SOURCE);
}

#[test]
fn missing_source_is_a_short_reply() {
    assert_eq!(lookup_miss("de"), "Dazu habe ich keine aktuelle Quelle.");
    assert_eq!(lookup_miss("de-AT"), "Dazu habe ich keine aktuelle Quelle.");
    assert_eq!(lookup_miss("fr"), "Je n'ai pas de source à jour pour ça.");
    assert_eq!(lookup_miss("en"), "I don't have a current source for that.");
    assert!(lookup_instruction("de", &[SOURCE.into()]).contains("kein eigenes Wissen"));
    assert!(lookup_instruction("en", &[SOURCE.into()]).contains("The source does not say"));
    assert!(source_speech(&[SOURCE.into()]).starts_with("Präsident"));
}

#[test]
fn source_speech_truncates_at_sentence_boundary() {
    let long = format!("{}. {}.", "A".repeat(120), "B".repeat(700));
    let cut = source_speech(&[long]);
    assert!(cut.ends_with('.'));
    assert!(cut.chars().count() <= SPEECH_MAX_CHARS);
    assert!(cut.starts_with(&"A".repeat(120)));
}

#[test]
fn country_facts_come_from_wikidata() {
    assert_eq!(fact_kind("Wie groß ist Deutschland?"), "area");
    assert_eq!(fact_kind("wie gross ist deutschland"), "area");
    assert_eq!(fact_kind("Wer ist der Präsident von Deutschland?"), "head");
    assert_eq!(fact_subject("Wer ist der Präsident von Deutschland?", "head"), "deutschland");
    assert_eq!(fact_kind("Wie lautet der Name vom Präsidenten der USA?"), "head");
    assert_eq!(fact_subject("Wie lautet der Name vom Präsidenten der USA?", "head"), "usa");
    assert_eq!(fact_kind("Wie groß ist Amerika in Quadratmetern?"), "area");
    assert_eq!(fact_subject("Wie groß ist Amerika in Quadratmetern?", "area"), "amerika");
    assert_eq!(fact_kind("Qui est le président des États-Unis?"), "head");
    assert_eq!(fact_kind("¿Quién es el presidente de España?"), "head");
    assert_eq!(fact_subject("¿Quién es el presidente de España?", "head"), "españa");
    assert_eq!(fact_kind("Wat is de hoofdstad van Nederland?"), "capital");
    assert_eq!(fact_subject("Wat is de hoofdstad van Nederland?", "capital"), "nederland");
    assert_eq!(fact_subject("Wie viele Einwohner hat Deutschland?", "population"), "deutschland");
    assert_eq!(fact_kind("How big is France?"), "area");
    assert_eq!(fact_subject("How big is France?", "area"), "france");
    assert_eq!(fact_subject("Wer ist der Bundeskanzler?", "government"), "deutschland");
    assert_eq!(fact_subject("wie groß ist denn deutschland", "area"), "deutschland");

    let search = json!({
        "search": [
            {"id": "Q1299", "description": "song by Rammstein"},
            {"id": "Q183", "description": "country in Central Europe"},
            {"id": "Q7318", "description": "Germany from 1933 to 1945"}
        ]
    });
    assert_eq!(pick_country(&search), "Q183");
    assert_eq!(
        pick_country(&json!({
            "search": [
                {"id": "Q980", "description": "federated state in the south of Germany"},
                {"id": "Q183", "description": "country in Central Europe"}
            ]
        })),
        "Q183"
    );
    assert_eq!(
        pick_country(&json!({
            "search": [{"id": "Q980", "description": "federated state in the south of Germany"}]
        })),
        "Q980"
    );
    assert_eq!(
        entity_label(&json!({"entities": {"Q22686": {"labels": {"mul": {"value": "Donald Trump"}}}}}), "Q22686", "de"),
        "Donald Trump"
    );
    assert_eq!(spoken_number("83467117", "de"), "83,5 Millionen");
    assert_eq!(spoken_number("83467117", "en"), "83.5 million");
    assert_eq!(spoken_number("357588", "de"), "357588");

    let claims = json!({
        "claims": {
            "P1082": [
                {"rank": "normal", "mainsnak": {"snaktype": "value", "datavalue": {"value": {"amount": "+70945000", "unit": "1"}}}},
                {"rank": "preferred", "mainsnak": {"snaktype": "value", "datavalue": {"value": {"amount": "+83467117", "unit": "1"}}}}
            ],
            "P2046": [
                {"rank": "preferred", "mainsnak": {"snaktype": "value", "datavalue": {"value": {"amount": "+357587.77", "unit": "km"}}}}
            ],
            "P35": [
                {"rank": "preferred", "mainsnak": {"snaktype": "value", "datavalue": {"value": {"id": "Q76658"}}}}
            ]
        }
    });
    assert_eq!(plain_amount(preferred_value(&claims, "P1082").unwrap()), "83467117");
    assert_eq!(plain_amount(preferred_value(&claims, "P2046").unwrap()), "357588");

    let labels = json!({
        "entities": {
            "Q183": {"labels": {"de": {"value": "Deutschland"}}},
            "Q76658": {"labels": {"de": {"value": "Frank-Walter Steinmeier"}}}
        }
    });
    assert_eq!(
        measure_sentence("de", "area", &entity_label(&labels, "Q183", "de"), "357588"),
        "Deutschland hat eine Fläche von 357588 Quadratkilometern."
    );
    assert_eq!(
        office_sentence("de", "head", "Deutschland", &entity_label(&labels, "Q76658", "de")),
        "Staatsoberhaupt von Deutschland ist Frank-Walter Steinmeier."
    );
    assert!(wikidata_claims_url("Q183", "P2046").contains("P2046"));

    let ranked =
        search_title(&json!({"query": {"search": [{"title": "Vincent Gross"}, {"title": "Deutschland"}]}}), "wie gross ist deutschland");
    assert_eq!(ranked, "Deutschland");
    let priced = search_title(
        &json!({"query": {"search": [{"title": "Großer Preis von Deutschland"}, {"title": "Deutschland"}]}}),
        "wie groß ist denn deutschland",
    );
    assert_eq!(priced, "Deutschland");
}

#[tokio::test]
async fn lookup_facts_uses_wikidata_and_caches_and_falls_back_to_wikipedia() {
    let calls = AtomicUsize::new(0);
    let cache = Mutex::new(Cache::default());
    let fetcher = |url: String| {
        calls.fetch_add(1, Ordering::SeqCst);
        async move {
            if url.contains("wbsearchentities") {
                json!({"search": [{"id": "Q183", "description": "country in Central Europe"}]}).to_string()
            } else if url.contains("wbgetclaims") {
                json!({"claims": {"P36": [{"rank": "preferred", "mainsnak": {"snaktype": "value", "datavalue": {"value": {"id": "Q64"}}}}]}}).to_string()
            } else if url.contains("wbgetentities") {
                json!({"entities": {"Q183": {"labels": {"de": {"value": "Deutschland"}}}, "Q64": {"labels": {"de": {"value": "Berlin"}}}}})
                    .to_string()
            } else if url.contains("list=search") {
                json!({"query": {"search": [{"title": "Mount Everest"}]}}).to_string()
            } else if url.contains("prop=extracts") {
                json!({"query": {"pages": {"1": {"extract": "Der Mount Everest ist 8848 Meter hoch."}}}}).to_string()
            } else {
                String::new()
            }
        }
    };

    let first = lookup_facts_cached("de", "Was ist die Hauptstadt von Deutschland?", &cache, &fetcher).await;
    assert_eq!(first, vec!["Die Hauptstadt von Deutschland ist Berlin."]);
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    // Second call hits the 6h cache without issuing any new HTTP requests.
    let second = lookup_facts_cached("de", "Was ist die Hauptstadt von Deutschland?", &cache, &fetcher).await;
    assert_eq!(second, first);
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    // Non-Wikidata question falls back to Wikipedia search + intro extract.
    let wiki = lookup_facts_cached("de", "Wie hoch ist der Mount Everest?", &cache, &fetcher).await;
    assert_eq!(wiki, vec!["Mount Everest. Der Mount Everest ist 8848 Meter hoch."]);
}

#[test]
fn genitive_and_inflected_german_fact_subjects_normalize_for_wikidata() {
    use super::wikidata::{fact_kind, fact_subject, subject_search_candidates};

    assert_eq!(fact_kind("Präsident Deutschlands"), "head");
    let subj = fact_subject("Präsident Deutschlands", "head");
    assert_eq!(subj, "deutschlands");
    assert!(subject_search_candidates(&subj).contains(&"deutschland".to_string()));

    assert_eq!(fact_kind("Wie ist der Name von dem Präsidenten von Deutsch für Deutschland?"), "head");
    let subj2 = fact_subject("Wie ist der Name von dem Präsidenten von Deutsch für Deutschland?", "head");
    assert!(!subj2.contains("name"));
    assert!(subject_search_candidates(&subj2).contains(&"deutschland".to_string()));
}
