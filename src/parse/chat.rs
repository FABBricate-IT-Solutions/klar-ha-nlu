use crate::lang::catalog;
use crate::parse::news::is_news;
use crate::parse::resolve::mentions_home;
use crate::types::HomeGraph;

pub fn wants_llm(tokens: &[String], home: &HomeGraph) -> bool {
    if only_thanks(tokens) {
        return true;
    }
    if tokens.is_empty() || (!is_casual(tokens) && !is_special(tokens)) {
        return false;
    }
    !has_home_domain_cue(tokens) && !looks_like_home(tokens, home)
}

/// Nothing but a thank-you. Vietnamese "cảm ơn" folds to "cam on", and "on" is a command in English.
fn only_thanks(tokens: &[String]) -> bool {
    catalog().chat_thanks().iter().any(|phrase| phrase.split_whitespace().eq(tokens.iter().map(String::as_str)))
}

pub fn is_ood(tokens: &[String], home: &HomeGraph) -> bool {
    if tokens.is_empty() || (!is_world_or_advice(tokens) && !is_open_question(tokens)) {
        return false;
    }
    !has_home_domain_cue(tokens) && !looks_like_home(tokens, home) && !wants_llm(tokens, home) && !is_news(tokens, home)
}

fn has_home_domain_cue(tokens: &[String]) -> bool {
    let cat = &catalog();
    cat.any(tokens, cat.media_nouns())
        || cat.any(tokens, cat.timer_nouns())
        || cat.any(tokens, cat.list_nouns())
        || crate::parse::calendar::mentions_calendar(tokens)
        || cat.any(tokens, cat.light_nouns())
        || cat.any(tokens, cat.cover_nouns())
        || cat.any(tokens, cat.lock_nouns())
        || cat.any(tokens, cat.climate_nouns())
        || cat.any(tokens, cat.tv_words())
        || tokens.iter().any(|token| {
            matches!(token.as_str(), "queue" | "playing" | "volume" | "lautstarke" | "wiedergabe" | "prozent" | "percent" | "percentage")
        })
}

pub(crate) fn looks_like_home(tokens: &[String], home: &HomeGraph) -> bool {
    mentions_home(tokens, home)
}

fn is_casual(tokens: &[String]) -> bool {
    let cat = &catalog();
    cat.any(tokens, cat.chat_greet())
        || cat.any(tokens, cat.chat_thanks())
        || cat.any(tokens, cat.chat_feeling())
        || (cat.any(tokens, cat.chat_identity()) && has_self_reference(tokens))
        || is_identity_question(tokens)
        || is_wellbeing_question(tokens)
}

fn has_self_reference(tokens: &[String]) -> bool {
    tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "du" | "dich"
                | "dir"
                | "dein"
                | "deine"
                | "deinen"
                | "deiner"
                | "deinem"
                | "deines"
                | "bist"
                | "you"
                | "your"
                | "yours"
                | "yourself"
                | "tu"
                | "toi"
                | "ton"
                | "ta"
                | "tes"
                | "vous"
                | "votre"
                | "vos"
                | "jij"
                | "je"
                | "jou"
                | "jouw"
                | "uw"
                | "bent"
                | "ti"
                | "te"
                | "tuo"
                | "tua"
                | "tuoi"
                | "tue"
                | "usted"
                | "tuyo"
                | "eres"
                | "voce"
                | "teu"
                | "ty"
                | "cie"
                | "twoj"
                | "twoja"
                | "twoje"
                | "dig"
                | "din"
                | "ditt"
                | "dina"
                | "sen"
                | "senin"
                | "klar"
                | "assistent"
                | "assistant"
                | "asistente"
                | "assistente"
        )
    })
}

fn is_identity_question(tokens: &[String]) -> bool {
    let who = tokens
        .iter()
        .any(|token| matches!(token.as_str(), "wer" | "who" | "qui" | "wie" | "quien" | "chi" | "quem" | "kto" | "vem" | "hvem" | "kim"));
    who && has_self_reference(tokens)
}

fn is_wellbeing_question(tokens: &[String]) -> bool {
    if is_world_or_advice(tokens) {
        return false;
    }
    let how = tokens.iter().any(|token| matches!(token.as_str(), "how" | "wie"));
    let feeling = tokens.iter().any(|token| matches!(token.as_str(), "geht" | "gehts" | "feeling" | "mood"))
        || (tokens.iter().any(|token| token == "you") && tokens.iter().any(|token| matches!(token.as_str(), "are" | "doing")));
    how && feeling
}

fn is_special(tokens: &[String]) -> bool {
    let cat = &catalog();
    (cat.any(tokens, cat.chat_tell())
        && (cat.any(tokens, cat.chat_yarn()) || tokens.iter().any(|t| t.contains("witz") || t.contains("joke"))))
        || cat.any(tokens, cat.chat_yarn())
}

fn is_world_or_advice(tokens: &[String]) -> bool {
    let cat = &catalog();
    cat.any(tokens, cat.chat_world()) || cat.any(tokens, cat.chat_advice())
}

fn is_open_question(tokens: &[String]) -> bool {
    let cat = &catalog();
    tokens.first().is_some_and(|t| cat.is_question_start(t))
        || tokens.iter().any(|t| cat.is_question_word(t) || cat.chat_open().contains(t.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::default_home;
    use crate::lang::{LangId, VerbKind};
    use crate::parse::news::briefing_followup;
    use crate::session::Session;
    use std::collections::HashSet;

    fn toks(text: &str) -> Vec<String> {
        crate::parse::normalize::tokenize(text)
    }

    #[test]
    fn chat_examples_go_to_llm() {
        let home = default_home();
        for text in [
            "Erzähle eine Geschichte",
            "Erzähle einen Witz",
            "Wie geht es dir",
            "Guten Morgen",
            "Danke",
            "Wer bist du",
            "Wie heißt du",
            "Wie ist dein Name",
            "Was kannst du",
            "Unterhalte mich",
            "Tell a joke",
            "How are you",
            "Who are you",
            "What is your name",
            "What can you do",
        ] {
            assert!(wants_llm(&toks(text), &home), "{text}");
            assert!(!is_ood(&toks(text), &home), "{text}");
        }
    }

    #[test]
    fn ood_world_questions_are_not_llm() {
        let home = default_home();
        for text in [
            "Wie ist das Wetter",
            "Was ist die Hauptstadt von Frankreich",
            "Was soll ich kochen",
            "Wer ist der Präsident von der USA",
            "Wie lautet der Name vom Präsidenten der USA",
            "Wie heißt der Präsident der USA",
            "Wie groß ist Amerika in Quadratmetern",
            "What's the weather",
            "What is the capital of France",
            "Who is the president of the United States",
            "Who are the Beatles",
            "How are volcanoes formed",
        ] {
            assert!(!wants_llm(&toks(text), &home), "{text}");
            assert!(is_ood(&toks(text), &home), "{text}");
        }
        for text in [
            "Qui est le président des États-Unis",
            "Wie is de premier van Nederland",
            "¿Quién es el presidente de Estados Unidos?",
            "Chi è il presidente degli Stati Uniti?",
        ] {
            assert!(!wants_llm(&toks(text), &home), "{text}");
        }
    }

    #[test]
    fn multilingual_ood_vs_identity_respects_self_reference() {
        let home = default_home();
        {
            let _guard = crate::lang::bind(&["fr".to_string()]);
            assert!(!wants_llm(&toks("Qui est le président des États-Unis"), &home));
            assert!(is_ood(&toks("Qui est le président des États-Unis"), &home));
            assert!(wants_llm(&toks("Qui es tu"), &home));
        }
        {
            let _guard = crate::lang::bind(&["nl".to_string()]);
            assert!(!wants_llm(&toks("Wie is de premier van Nederland"), &home));
            assert!(is_ood(&toks("Wie is de premier van Nederland"), &home));
            assert!(wants_llm(&toks("Wie ben jij"), &home));
        }
    }

    #[test]
    fn no_language_pack_leaks_action_verbs_into_chat_lists() {
        for &id in LangId::all() {
            let pack = id.pack();
            let action_verbs: HashSet<&str> = pack
                .verbs
                .iter()
                .filter(|(_, kind)| {
                    matches!(kind, VerbKind::On | VerbKind::Off | VerbKind::Open | VerbKind::Close | VerbKind::Lock | VerbKind::Unlock)
                })
                .map(|(word, _)| *word)
                .collect();
            for (field, list) in
                [("greet", pack.chat.greet), ("identity", pack.chat.identity), ("yarn", pack.chat.yarn), ("open", pack.chat.open)]
            {
                for &word in list {
                    assert!(!action_verbs.contains(word), "pack {} leaks action verb {:?} in chat.{}", id.code(), word, field);
                }
            }
        }
    }

    #[test]
    fn home_stays_on_nlu() {
        let home = default_home();
        for text in [
            "Licht im Wohnzimmer an",
            "Wie ist der Status der Küche",
            "Wie warm ist es im Schlafzimmer",
            "mach es aus",
            "Timer eine Minute",
            "Wo ist R2D2",
        ] {
            assert!(!wants_llm(&toks(text), &home), "{text}");
        }
    }

    #[test]
    fn garbage_is_not_chat() {
        let home = default_home();
        assert!(!wants_llm(&toks("asdfghjkl qwerty"), &home));
    }

    #[test]
    fn llm_chat_keeps_story_replies() {
        let home = default_home();
        let mut session = Session::new();
        session.last_heard = Some(crate::session::LastHeard {
            text: "erzähl eine geschichte".into(),
            decision: "chat".into(),
            speech: String::new(),
            reason: None,
            area: Some("wohnzimmer".into()),
            names: Vec::new(),
            trigger_word: None,
        });
        for text in ["über einen Elefanten", "länger", "egal", "science fiction"] {
            assert!(briefing_followup(&toks(text), &home, &session), "{text}");
        }
        for text in ["Licht im Wohnzimmer aus", "mach sie aus"] {
            assert!(!briefing_followup(&toks(text), &home, &session), "{text}");
        }
        session.briefing = true;
        assert!(!briefing_followup(&toks("egal"), &home, &session));
    }
}
