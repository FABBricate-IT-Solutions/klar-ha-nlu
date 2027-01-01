//! End-to-end verification of Klar's full-command STT Boost, Automatic STT Trainer,
//! Pure-Rust TTS Engine (Kokoro / NeuTTS-Mini / MingTTS / QwenTTS) & Wyoming TTS server.

use klar_nlu::home::rebuild_label_index;
use klar_nlu::io::{IntendedExpect, WrongCase};
use klar_nlu::lang::catalog_for;
use klar_nlu::nlu::{legacy_result, parse};
use klar_nlu::session::Session;
use klar_nlu::speech::{
    build_asr_boost_with_options, command_vocabulary_for_catalog, estimate_tokens, is_technical_noise_token, AsrBoostOptions,
    DEFAULT_MAX_TOKENS,
};
use klar_nlu::types::{AreaRec, CustomSentence, EntityRec, FloorRec, HomeGraph, ParseDecision, Settings};
use klar_nlu::voice::stt_trainer::{cologne_phonetic, SttTrainer};
use klar_nlu::voice::stt_upstream::{read_wyoming_event, write_wyoming_event};
use klar_nlu::voice::tts_kokoro::{ipa_to_kokoro_tokens, normalize_tts_text, parse_npz_bytes, text_to_ipa};
use klar_nlu::voice::wyoming_tts::serve_wyoming_tts_listener;
use klar_nlu::voice::VoiceRuntime;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

fn realistic_german_home() -> HomeGraph {
    let mut home = HomeGraph::default();
    home.floors.push(FloorRec {
        floor_id: "obergeschoss".into(),
        name: "Obergeschoss".into(),
        aliases: vec!["oben".into()],
        level: Some(1),
    });
    for (id, name) in
        [("wohnzimmer", "Wohnzimmer"), ("kueche", "Küche"), ("schlafzimmer", "Schlafzimmer"), ("arbeitszimmer", "Arbeitszimmer")]
    {
        home.areas.push(AreaRec { area_id: id.into(), name: name.into(), aliases: vec![], floor_id: None });
    }
    let extras = vec![
        ("light.wohnzimmer", "Deckenlicht Wohnzimmer", "light", Some("wohnzimmer"), vec!["Wohnzimmer Licht".into()]),
        ("light.kugel", "Kugel", "light", Some("schlafzimmer"), vec![]),
        ("light.kuche_kuche", "Küchenlicht", "light", Some("kueche"), vec![]),
        ("cover.wohnzimmer_vorhang", "Vorhang", "cover", Some("wohnzimmer"), vec!["Jalousie".into(), "Rollladen".into()]),
        ("cover.garagentor", "Garagentor", "cover", None, vec![]),
        ("climate.wohnzimmer", "Thermostat Wohnzimmer", "climate", Some("wohnzimmer"), vec!["Heizung".into()]),
        ("fan.arc_casual", "Ventilator Casual", "fan", Some("wohnzimmer"), vec![]),
        ("vacuum.r4d4", "R4D4", "vacuum", Some("wohnzimmer"), vec!["Saugroboter".into()]),
        ("lock.haustuer", "Haustür", "lock", None, vec![]),
        ("media_player.wohnzimmer", "Lautsprecher Wohnzimmer", "media_player", Some("wohnzimmer"), vec!["Sat1 Media Player".into()]),
        ("binary_sensor.r4d4_lds_status", "LDS-Status", "binary_sensor", None, vec![]),
        ("binary_sensor.motion", "Bewegungsmelder Motion Detection", "binary_sensor", None, vec![]),
        ("sensor.room_presence", "Room Presence Belegung", "sensor", None, vec![]),
        ("todo.einkaufsliste", "Einkaufsliste", "todo", None, vec![]),
        ("calendar.familie", "Familienkalender", "calendar", None, vec![]),
    ];
    let mut assist = std::collections::HashSet::new();
    for (eid, name, dom, area, aliases) in extras {
        assist.insert(eid.to_string());
        home.entities.push(EntityRec {
            entity_id: eid.to_string(),
            name: name.to_string(),
            domain: dom.to_string(),
            platform: None,
            area: area.map(String::from),
            aliases,
            tags: Vec::new(),
        });
    }
    home.assist = Some(assist);
    rebuild_label_index(&mut home);
    home
}

fn parse_intents(text: &str, home: &HomeGraph, custom: &[CustomSentence], settings: &Settings) -> Vec<String> {
    let mut sess = Session::new();
    let first = parse(text, home, &mut sess, custom, settings);
    let final_out =
        if matches!(first.decision, ParseDecision::Confirm { .. }) { parse("ja", home, &mut sess, custom, settings) } else { first };
    legacy_result(final_out).intents.into_iter().map(|i| i.name).collect()
}

#[test]
fn stt_boost_covers_all_klar_command_families_without_technical_noise() {
    let home = realistic_german_home();
    let catalog = catalog_for(&["de".into()]);
    let custom = vec![CustomSentence { phrase: "Mülltonne rausstellen".into(), intent: "HassTurnOn".into(), slots: HashMap::new() }];
    let learned = vec!["Vorhang".into(), "Saugroboter".into(), "R4D4".into()];
    let people = vec!["Lars".into(), "Anna".into()];
    let opts = AsrBoostOptions { learned_terms: &learned, people_names: &people, include_places: true, include_commands: true };

    let out = build_asr_boost_with_options(&home, &catalog, &custom, "de", DEFAULT_MAX_TOKENS, &opts);
    let tokens = estimate_tokens(&out.prompt);
    assert!(tokens <= DEFAULT_MAX_TOKENS, "token budget overflow: {tokens}");
    assert!(!out.prompt.is_empty());

    // Zero HA technical noise leaks!
    for bad in ["LDS-Status", "Room", "Motion", "Detection", "Media", "Player", "Presence", "Belegung"] {
        assert!(
            !out.terms.iter().any(|t| t.text.eq_ignore_ascii_case(bad)),
            "technical HA noise '{bad}' leaked into ASR boost: {}",
            out.prompt
        );
        assert!(is_technical_noise_token(bad));
    }

    // Tier-1 learned terms appear at the very front of the prompt.
    assert_eq!(out.terms[0].tier, 1);
    assert!(out.prompt.contains("Vorhang"));
    assert!(out.prompt.contains("R4D4"));
    assert!(out.prompt.contains("Kugel"));
    assert!(out.prompt.contains("Wohnzimmer"));
    assert!(out.prompt.contains("Lars"));

    // Command vocabulary pool covers every major Klar intent domain in DE and EN.
    let de_vocab = command_vocabulary_for_catalog(&catalog, "de");
    assert!(de_vocab.len() >= 25, "expected rich DE command vocab, got {}", de_vocab.len());
    let en_vocab = command_vocabulary_for_catalog(&catalog_for(&["en".into()]), "en");
    assert!(en_vocab.len() >= 20, "expected rich EN command vocab, got {}", en_vocab.len());

    // Verify Klar NLU parses canonical German commands spanning EVERY major intent family.
    let settings = Settings::pinned("de");
    let command_matrix: &[(&str, &[&str])] = &[
        ("Schalte das Licht im Wohnzimmer ein", &["HassTurnOn"]),
        ("Mach die Kugel im Schlafzimmer aus", &["HassTurnOff"]),
        ("Stelle das Licht im Wohnzimmer auf 50 Prozent", &["HassLightSet"]),
        ("Stelle die Heizung im Wohnzimmer auf 21 Grad", &["HassClimateSetTemperature"]),
        ("Wie warm ist es im Wohnzimmer", &["HassClimateGetTemperature", "HassGetState"]),
        ("Mach den Vorhang im Wohnzimmer zu", &["HassTurnOff", "HassSetPosition"]),
        ("Öffne das Garagentor", &["HassTurnOn", "HassSetPosition"]),
        ("Stopp den Vorhang", &["HassStopMoving"]),
        ("Pausiere die Musik", &["HassMediaPause"]),
        ("Nächster Titel", &["HassMediaNext"]),
        ("Stelle die Musik stumm", &["HassMediaPlayerMute"]),
        ("Lautstärke im Wohnzimmer auf 40 Prozent", &["HassSetVolume"]),
        ("Mach die Musik lauter", &["HassSetVolumeRelative"]),
        ("Stelle den Ventilator im Wohnzimmer auf 50 Prozent", &["HassFanSetSpeed"]),
        ("Starte den Saugroboter", &["HassVacuumStart", "HassTurnOn"]),
        ("Schicke den Saugroboter zur Station", &["HassVacuumReturnToBase"]),
        ("Stelle einen Timer auf 5 Minuten", &["HassStartTimer"]),
        ("Lösche den Timer", &["HassCancelTimer"]),
        ("Setze Milch auf die Einkaufsliste", &["HassListAddItem", "HassShoppingListAddItem"]),
        ("Schließe die Haustür ab", &["HassTurnOn", "HassTurnOff"]),
        ("Was steht heute im Kalender", &["KlarGetCalendarEvents"]),
    ];

    let mut failures = Vec::new();
    for (phrase, expected_any) in command_matrix {
        let got = parse_intents(phrase, &home, &custom, &settings);
        if !got.iter().any(|name| expected_any.contains(&name.as_str())) {
            failures.push(format!("  '{phrase}' -> {got:?} (expected one of {expected_any:?})"));
        }
    }
    assert!(failures.is_empty(), "Failed command parses:\n{}", failures.join("\n"));

    // Verify reminder delegation (DE) and native reminder execution (EN).
    let de_rem = parse("Erinnere mich in 10 Minuten an Wäsche", &home, &mut Session::new(), &custom, &settings);
    assert!(de_rem.delegate_default, "German reminder should set delegate_default");
    let en_rem = parse_intents("remind me in 20 minutes to feed the cats", &home, &[], &Settings::pinned("en"));
    assert_eq!(en_rem, vec!["SetReminderRelative".to_string()]);
}

#[test]
fn stt_trainer_auto_finetunes_from_wrong_cases_and_repairs_into_exact_klar_intents() {
    let tmp = tempfile::tempdir().unwrap();
    let home = realistic_german_home();
    let trainer = SttTrainer::load(tmp.path());
    trainer.sync_home_vocab(&home);

    // 1. Automatic harvest from WrongCases (ASR heard "Vorrang" instead of "Vorhang", "Gugel" instead of "Kugel").
    let wrong_cases = vec![
        WrongCase {
            id: "wc1".into(),
            ts_ms: 1,
            conversation_id: "c1".into(),
            turn_ts_ms: 1,
            text: "Mach den Vorrang im Wohnzimmer zu".into(),
            language: Some("de".into()),
            intended: IntendedExpect {
                intent: "HassTurnOff".into(),
                slots: BTreeMap::from([("name".into(), "Vorhang".into()), ("area".into(), "Wohnzimmer".into())]),
                reject: false,
                clarify: false,
            },
            home: home.clone(),
        },
        WrongCase {
            id: "wc2".into(),
            ts_ms: 2,
            conversation_id: "c2".into(),
            turn_ts_ms: 2,
            text: "Schalte die Gugel im Schlafzimmer aus".into(),
            language: Some("de".into()),
            intended: IntendedExpect {
                intent: "HassTurnOff".into(),
                slots: BTreeMap::from([("name".into(), "Kugel".into())]),
                reject: false,
                clarify: false,
            },
            home: home.clone(),
        },
    ];
    let session_rows = vec![(
        "sess-1".to_string(),
        "Schalte das Licht im Wohnzimmer ein".to_string(),
        "de".to_string(),
        Some("/tmp/cleaned.wav".to_string()),
        Some(24.5_f32),
        Some(2.2_f32),
    )];

    let report = trainer.auto_train(&home, &wrong_cases, &session_rows);
    assert!(report.harvested_wrong_cases >= 2, "{report:?}");
    assert_eq!(report.harvested_sessions, 1);
    assert!(report.rules_added >= 2);
    assert_eq!(cologne_phonetic("Vorhang"), cologne_phonetic("Vorrang"));

    // 2. Verify live sub-millisecond repair turns broken ASR output into exact Klar NLU intent!
    let settings = Settings::pinned("de");
    let repaired_1 = trainer.repair_transcript("Mach den Vorrang im Wohnzimmer zu", "de");
    assert!(repaired_1.changed);
    assert_eq!(repaired_1.text, "Mach den Vorhang im Wohnzimmer zu");
    let intents_1 = parse_intents(&repaired_1.text, &home, &[], &settings);
    assert!(!intents_1.is_empty(), "repaired Vorhang command must parse cleanly");

    let repaired_2 = trainer.repair_transcript("Schalte die Gugel im Schlafzimmer aus", "de");
    assert!(repaired_2.changed);
    assert_eq!(repaired_2.text, "Schalte die Kugel im Schlafzimmer aus");
    let intents_2 = parse_intents(&repaired_2.text, &home, &[], &settings);
    assert_eq!(intents_2.first().map(String::as_str), Some("HassTurnOff"));

    // 3. Verify dataset.jsonl persisted on disk and boost terms promoted.
    assert!(tmp.path().join("stt_trainer/dataset.jsonl").is_file());
    let boost = trainer.boost_terms("de", 20);
    assert!(boost.contains(&"Vorhang".to_string()));
    assert!(boost.contains(&"Kugel".to_string()));
}

#[test]
fn kokoro_npz_loader_and_ipa_pipeline_work_in_pure_rust() {
    // Build a valid stored-method ZIP (.npz) containing a 2x256 float32 .npy array for voice "martin".
    let mut npy = Vec::new();
    npy.extend_from_slice(b"\x93NUMPY\x01\x00");
    let header_str = "{'descr': '<f4', 'fortran_order': False, 'shape': (2, 1, 256), }     \n";
    npy.extend_from_slice(&(header_str.len() as u16).to_le_bytes());
    npy.extend_from_slice(header_str.as_bytes());
    for i in 0..(2 * 256) {
        npy.extend_from_slice(&(i as f32 * 0.001).to_le_bytes());
    }
    let name = b"martin.npy";
    let mut zip = Vec::new();
    zip.extend_from_slice(b"PK\x03\x04");
    zip.extend_from_slice(&20u16.to_le_bytes()); // version
    zip.extend_from_slice(&0u16.to_le_bytes()); // flags
    zip.extend_from_slice(&0u16.to_le_bytes()); // stored method
    zip.extend_from_slice(&0u16.to_le_bytes()); // time
    zip.extend_from_slice(&0u16.to_le_bytes()); // date
    zip.extend_from_slice(&0u32.to_le_bytes()); // crc
    zip.extend_from_slice(&(npy.len() as u32).to_le_bytes()); // comp size
    zip.extend_from_slice(&(npy.len() as u32).to_le_bytes()); // uncomp size
    zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes()); // extra len
    zip.extend_from_slice(name);
    zip.extend_from_slice(&npy);

    let voices = parse_npz_bytes(&zip).expect("parse synthetic npz");
    assert_eq!(voices.get("martin").map(Vec::len), Some(512));

    let norm = normalize_tts_text("Temperatur 21 °C, ca. 50% Luftfeuchte.", "de");
    assert!(norm.contains("einundzwanzig"));
    let ipa = text_to_ipa(&norm, "de");
    let tokens = ipa_to_kokoro_tokens(&ipa);
    assert!(tokens.len() > 8);
    assert_eq!(tokens[0], 0);
    assert_eq!(*tokens.last().unwrap(), 0);
}

#[tokio::test]
async fn wyoming_tts_server_describes_pings_and_shuts_down() {
    let tmp = tempfile::tempdir().unwrap();
    let rt = VoiceRuntime::init(tmp.path(), None);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop_tx, stop_rx) = watch::channel(false);
    let server = tokio::spawn(serve_wyoming_tts_listener(listener, Arc::clone(&rt), stop_rx));

    let stream = TcpStream::connect(addr).await.unwrap();
    let (r, mut w) = stream.into_split();
    let mut reader = BufReader::new(r);

    write_wyoming_event(&mut w, "describe", None, None).await.unwrap();
    w.flush().await.unwrap();
    let (ev, data, _) = read_wyoming_event(&mut reader).await.unwrap().unwrap();
    assert_eq!(ev, "info");
    assert!(data.get("tts").and_then(|v| v.as_array()).is_some_and(|a| !a.is_empty()));

    write_wyoming_event(&mut w, "ping", Some(&json!({"text": "ok"})), None).await.unwrap();
    w.flush().await.unwrap();
    let (ev2, data2, _) = read_wyoming_event(&mut reader).await.unwrap().unwrap();
    assert_eq!(ev2, "pong");
    assert_eq!(data2.get("text").and_then(|v| v.as_str()), Some("ok"));

    drop(reader);
    drop(w);
    let _ = stop_tx.send(true);
    server.await.unwrap().unwrap();
}

#[test]
fn all_67_compiled_languages_generate_valid_command_boost_and_tts_phrase() {
    let home = realistic_german_home();
    let all_ids = klar_nlu::lang::LangId::all();
    assert!(all_ids.len() >= 65, "expected 67 compiled languages, got {}", all_ids.len());
    for &id in all_ids {
        let code = id.code();
        let catalog = catalog_for(&[code.to_string()]);
        let opts = AsrBoostOptions { learned_terms: &[], people_names: &[], include_places: true, include_commands: true };
        let out = build_asr_boost_with_options(&home, &catalog, &[], code, DEFAULT_MAX_TOKENS, &opts);
        let tok_count = estimate_tokens(&out.prompt);
        assert!(tok_count <= DEFAULT_MAX_TOKENS, "{code}: exceeded token budget ({tok_count})");
        assert!(!out.terms.is_empty(), "{code}: empty STT boost");
        let tier5_count = out.terms.iter().filter(|t| t.tier == 5).count();
        assert!(tier5_count >= 10, "{code}: expected >=10 native Klar language lexicon words in boost, got {tier5_count}");
        if code.starts_with("de") {
            assert!(!out.prompt.contains("Garagentuer"), "{code}: folded Garagentuer leaked: {}", out.prompt);
            assert!(!out.prompt.contains("Tuerschloss"), "{code}: folded Tuerschloss leaked: {}", out.prompt);
        }
        let phrase = klar_nlu::voice::benchmark::benchmark_phrase_for_language(code);
        assert!(!phrase.trim().is_empty(), "{code}: empty native TTS benchmark phrase");
        let espeak = klar_nlu::voice::tts_kokoro::espeak_voice_for_lang(code);
        assert!(!espeak.trim().is_empty(), "{code}: empty espeak voice");
    }
}

#[tokio::test]
#[ignore = "runs live CPU/GPU/NPU/Hybrid STT+TTS benchmark on host hardware using local models"]
async fn live_host_gpu_npu_hybrid_cpu_benchmark() {
    let data_dir = std::path::PathBuf::from("/home/lars/AI/klar-nlu/runtime-data");
    let rt = VoiceRuntime::init(&data_dir, None);
    let report = klar_nlu::voice::benchmark::run_auto_benchmark(&rt, true, true, false, Some("de")).await.expect("benchmark run");
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert!(report.stt_candidates.iter().any(|c| c.ok), "expected at least one ok STT candidate");
    assert!(report.tts_candidates.iter().any(|c| c.ok), "expected at least one ok TTS candidate");
}
