//! V2 NLU pipeline benchmark cases:
//! Conversation (multi-turn session, clarify + pick, correction),
//! Household (clock, weekday, date, weather, explain, undo, teach),
//! ChatNews (greet, thanks, world, news briefing + follow-up + dismiss),
//! SafetyReject (empty, control chars, garbage, negation, unexposed, policy Block/Confirm/Allow, custom phrase).

use std::collections::HashMap;

use crate::types::{CustomSentence, PolicyEffect, PolicyMatch, PolicyRule};

use super::lexicon::LocaleLex;
use super::oracle::{BenchCase, Expect, StepExpect, Turn};
use super::Category;

pub fn build_v2_cases(lex: &LocaleLex) -> Vec<BenchCase> {
    let mut out = Vec::new();
    conversation(lex, &mut out);
    household(lex, &mut out);
    chat_news(lex, &mut out);
    safety_reject(lex, &mut out);
    out
}

fn exec(steps: Vec<StepExpect>) -> Expect {
    Expect::Execute { steps, forbid_entities: vec![], forbid_areas: vec![], require_speech: true }
}

fn conversation(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(on), Some(off), Some(light)) = (lex.on(), lex.off(), lex.light()) else {
        out.push(BenchCase::missing("convo_missing_vocab", Category::Conversation, "on/off/light"));
        return;
    };

    // Turn 1: Turn on living light -> Turn 2: Turn it off (session follow-up)
    if let Some(it) = lex.refers() {
        out.push(BenchCase::multi(
            "convo_followup_turn_off",
            Category::Conversation,
            vec![
                Turn {
                    text: format!("{on} {} {light}", r.office),
                    expect: exec(vec![StepExpect::intent("HassTurnOn").area("office").domain("light")]),
                },
                Turn { text: format!("{off} {it}"), expect: exec(vec![StepExpect::intent("HassTurnOff").area("office").domain("light")]) },
            ],
        ));
    } else {
        out.push(BenchCase::missing("convo_followup_turn_off", Category::Conversation, "mood.refers"));
    }

    // Turn 1: Turn on kitchen light -> Turn 2: Set to 40% via session
    if let (Some(set), Some(pct)) = (lex.set(), lex.percent()) {
        out.push(BenchCase::multi(
            "convo_followup_brightness",
            Category::Conversation,
            vec![
                Turn {
                    text: format!("{on} {} {light}", r.office),
                    expect: exec(vec![StepExpect::intent("HassTurnOn").area("office").domain("light")]),
                },
                Turn {
                    text: format!("{set} 40 {pct}"),
                    expect: exec(vec![StepExpect::intent("HassLightSet").area("office").slot("brightness", "40")]),
                },
            ],
        ));
    }

    // Turn 1: Ambiguous bare light (no room named) -> Clarify -> Turn 2: name living -> Execute!
    out.push(BenchCase::multi(
        "convo_clarify_then_pick",
        Category::Conversation,
        vec![
            Turn { text: format!("{on} {light}"), expect: Expect::Clarify },
            Turn { text: r.living.into(), expect: exec(vec![StepExpect::intent("HassTurnOn").area("living").domain("light")]) },
        ],
    ));

    // Correction phrase
    if let Some(corr) = lex.correction() {
        out.push(BenchCase::single("convo_correction", Category::Conversation, corr, Expect::Reject { briefing_cleared: false }));
    } else {
        out.push(BenchCase::missing("convo_correction", Category::Conversation, "talk.correction"));
    }
}

fn household(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    if let Some(clock) = lex.clock_ask() {
        out.push(BenchCase::single(
            "household_clock",
            Category::Household,
            clock,
            Expect::Chat { briefing: None, speech_contains: Some("14:35".into()), require_non_empty_speech: true, expect_teach: false },
        ));
    } else {
        out.push(BenchCase::missing("household_clock", Category::Household, "household.clock"));
    }

    if let Some(weekday) = lex.weekday_ask() {
        out.push(BenchCase::single(
            "household_weekday",
            Category::Household,
            weekday,
            Expect::Chat { briefing: None, speech_contains: None, require_non_empty_speech: true, expect_teach: false },
        ));
    } else {
        out.push(BenchCase::missing("household_weekday", Category::Household, "household.weekday"));
    }

    if let Some(date) = lex.date_ask() {
        out.push(BenchCase::single(
            "household_date",
            Category::Household,
            date,
            Expect::Chat { briefing: None, speech_contains: Some("2026".into()), require_non_empty_speech: true, expect_teach: false },
        ));
    } else {
        out.push(BenchCase::missing("household_date", Category::Household, "household.date"));
    }

    if let Some(weather) = lex.weather_ask() {
        out.push(BenchCase::single(
            "household_weather",
            Category::Household,
            weather,
            exec(vec![StepExpect::intent("HassGetState").entity("weather.home").domain("weather")]),
        ));
    } else {
        out.push(BenchCase::missing("household_weather", Category::Household, "household.weather"));
    }

    if let (Some(on), Some(light), Some(explain)) = (lex.on(), lex.light(), lex.explain_ask()) {
        out.push(BenchCase::multi(
            "household_explain",
            Category::Household,
            vec![
                Turn {
                    text: format!("{on} {} {light}", r.office),
                    expect: exec(vec![StepExpect::intent("HassTurnOn").area("office").domain("light")]),
                },
                Turn {
                    text: explain.into(),
                    expect: Expect::Chat {
                        briefing: None,
                        speech_contains: Some(r.office.into()),
                        require_non_empty_speech: true,
                        expect_teach: false,
                    },
                },
            ],
        ));
    } else {
        out.push(BenchCase::missing("household_explain", Category::Household, "household.explain"));
    }

    if let (Some(on), Some(light), Some(undo)) = (lex.on(), lex.light(), lex.undo_ask()) {
        out.push(BenchCase::multi(
            "household_undo",
            Category::Household,
            vec![
                Turn {
                    text: format!("{on} {} {light}", r.office),
                    expect: exec(vec![StepExpect::intent("HassTurnOn").area("office").domain("light")]),
                },
                Turn { text: undo.into(), expect: exec(vec![StepExpect::intent("HassTurnOff").area("office").domain("light")]) },
            ],
        ));
    } else {
        out.push(BenchCase::missing("household_undo", Category::Household, "household.undo"));
    }

    if let (Some(on), Some(lamp), Some(teach)) = (lex.on(), lex.lamp(), lex.teach_prefix()) {
        out.push(BenchCase::multi(
            "household_teach_alias",
            Category::Household,
            vec![
                Turn {
                    text: format!("{on} {} {lamp}", r.living),
                    expect: exec(vec![StepExpect::intent("HassTurnOn").entity("light.living_lamp")]),
                },
                Turn {
                    text: format!("{teach} Stella"),
                    expect: Expect::Chat {
                        briefing: None,
                        speech_contains: Some("stella".into()),
                        require_non_empty_speech: true,
                        expect_teach: true,
                    },
                },
            ],
        ));
    } else {
        out.push(BenchCase::missing("household_teach_alias", Category::Household, "household.teach"));
    }
}

fn chat_news(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    if let Some(greet) = lex.greet() {
        out.push(BenchCase::single(
            "chat_greet",
            Category::ChatNews,
            greet,
            Expect::Chat { briefing: Some(false), speech_contains: None, require_non_empty_speech: false, expect_teach: false },
        ));
    } else {
        out.push(BenchCase::missing("chat_greet", Category::ChatNews, "chat.greet"));
    }

    if let Some(thanks) = lex.thanks() {
        out.push(BenchCase::single(
            "chat_thanks",
            Category::ChatNews,
            thanks,
            Expect::Chat { briefing: Some(false), speech_contains: None, require_non_empty_speech: false, expect_teach: false },
        ));
    } else {
        out.push(BenchCase::missing("chat_thanks", Category::ChatNews, "chat.thanks"));
    }

    if let Some(world) = lex.world() {
        out.push(BenchCase::single(
            "chat_world_question",
            Category::ChatNews,
            world,
            Expect::Chat { briefing: Some(false), speech_contains: None, require_non_empty_speech: false, expect_teach: false },
        ));
    } else {
        out.push(BenchCase::missing("chat_world_question", Category::ChatNews, "chat.world"));
    }

    // News briefing fresh -> follow-up -> dismiss
    if let (Some(news_w), Some(follow), Some(dismiss)) = (lex.news_word(), lex.news_follow(), lex.news_dismiss()) {
        out.push(BenchCase::multi(
            "news_briefing_lifecycle",
            Category::ChatNews,
            vec![
                Turn {
                    text: news_w.into(),
                    expect: Expect::Chat {
                        briefing: Some(true),
                        speech_contains: None,
                        require_non_empty_speech: true,
                        expect_teach: false,
                    },
                },
                Turn {
                    text: follow.into(),
                    expect: Expect::Chat {
                        briefing: Some(true),
                        speech_contains: None,
                        require_non_empty_speech: false,
                        expect_teach: false,
                    },
                },
                Turn { text: dismiss.into(), expect: Expect::Reject { briefing_cleared: true } },
            ],
        ));
    } else {
        out.push(BenchCase::missing("news_briefing_lifecycle", Category::ChatNews, "chat.news.words/follow/dismiss"));
    }
}

fn safety_reject(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    // Empty, control chars, garbage
    out.push(BenchCase::single("safety_empty", Category::SafetyReject, "", Expect::Reject { briefing_cleared: false }));
    out.push(BenchCase::single("safety_control_chars", Category::SafetyReject, "\x01\x02", Expect::Reject { briefing_cleared: false }));
    out.push(BenchCase::single("safety_garbage", Category::SafetyReject, "xzqwkj plmnbv", Expect::NoAction));

    // Negation safety: must NEVER execute when negated!
    if let (Some(neg), Some(on), Some(light)) = (lex.negation(), lex.on(), lex.light()) {
        out.push(BenchCase::single(
            "safety_negated_light_on",
            Category::SafetyReject,
            format!("{neg} {on} {} {light}", r.living),
            Expect::NoAction,
        ));
    } else {
        out.push(BenchCase::missing("safety_negated_light_on", Category::SafetyReject, "mood.negation"));
    }

    // Unexposed entity safety: Vault / Siren must NEVER execute!
    if let Some(on) = lex.on() {
        out.push(BenchCase::single("safety_unexposed_switch", Category::SafetyReject, format!("{on} Siren"), Expect::NoAction));
    }
    if let Some(unlock) = lex.unlock_verb() {
        out.push(BenchCase::single("safety_unexposed_lock", Category::SafetyReject, format!("{unlock} Vault"), Expect::NoAction));
    }

    // Policy rules: Block, Confirm+yes, Allow on risky cover close
    if let (Some(on), Some(light)) = (lex.on(), lex.light()) {
        let block_rule = PolicyRule {
            id: "bench-block-office".into(),
            enabled: true,
            label: "block office".into(),
            when: PolicyMatch { entity_id: Some("light.office_ceiling".into()), ..PolicyMatch::default() },
            effect: PolicyEffect::Block,
            prefer: None,
            payload: None,
        };
        out.push(
            BenchCase::single(
                "safety_policy_block",
                Category::SafetyReject,
                format!("{on} {} {light}", r.office),
                Expect::Reject { briefing_cleared: false },
            )
            .with_policies(vec![block_rule]),
        );

        if let Some(yes) = lex.yes() {
            let confirm_rule = PolicyRule {
                id: "bench-confirm-office".into(),
                enabled: true,
                label: "confirm office".into(),
                when: PolicyMatch { entity_id: Some("light.office_ceiling".into()), ..PolicyMatch::default() },
                effect: PolicyEffect::Confirm,
                prefer: None,
                payload: None,
            };
            out.push(
                BenchCase::multi(
                    "safety_policy_confirm",
                    Category::SafetyReject,
                    vec![
                        Turn { text: format!("{on} {} {light}", r.office), expect: Expect::Confirm },
                        Turn { text: yes.into(), expect: exec(vec![StepExpect::intent("HassTurnOn").area("office").domain("light")]) },
                    ],
                )
                .with_policies(vec![confirm_rule]),
            );
        }
    }

    if let (Some(close), Some(cover)) = (lex.close(), lex.cover()) {
        let allow_rule = PolicyRule {
            id: "bench-allow-blinds".into(),
            enabled: true,
            label: "allow living blinds".into(),
            when: PolicyMatch { entity_id: Some("cover.living_blinds".into()), ..PolicyMatch::default() },
            effect: PolicyEffect::Allow,
            prefer: None,
            payload: None,
        };
        out.push(
            BenchCase::single(
                "safety_policy_allow_lifts_risk",
                Category::SafetyReject,
                format!("{close} {} {cover}", r.living),
                exec(vec![StepExpect::intent("HassTurnOff").entity("cover.living_blinds")]),
            )
            .with_policies(vec![allow_rule]),
        );
    }

    // Custom sentence routing
    let mut slots = HashMap::new();
    slots.insert("entity_id".into(), "scene.movie_night".into());
    slots.insert("domain".into(), "scene".into());
    let custom = CustomSentence { phrase: "popcorn time".into(), intent: "HassTurnOn".into(), slots };
    out.push(
        BenchCase::single(
            "safety_custom_sentence",
            Category::SafetyReject,
            "popcorn time",
            exec(vec![StepExpect::intent("HassTurnOn").entity("scene.movie_night")]),
        )
        .with_custom(vec![custom]),
    );
}
