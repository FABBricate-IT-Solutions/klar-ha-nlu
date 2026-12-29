//! Rich domain benchmark cases:
//! Media (Transport, Volume, Music Assistant), Timers, Lists, Calendar CRUD,
//! Scenes & Scripts, Queries, MultiClause.

use super::lexicon::LocaleLex;
use super::oracle::{BenchCase, Expect, StepExpect};
use super::Category;

pub fn build_rich_cases(lex: &LocaleLex) -> Vec<BenchCase> {
    let mut out = Vec::new();
    media(lex, &mut out);
    timers(lex, &mut out);
    lists(lex, &mut out);
    calendar(lex, &mut out);
    scenes_scripts(lex, &mut out);
    queries(lex, &mut out);
    multi_clause(lex, &mut out);
    out
}

fn exec(steps: Vec<StepExpect>) -> Expect {
    Expect::Execute { steps, forbid_entities: vec![], forbid_areas: vec![], require_speech: true }
}

fn media(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let Some(music_n) = lex.music_noun() else {
        out.push(BenchCase::missing("media_missing_noun", Category::Media, "nouns.media_nouns (music)"));
        return;
    };

    if let Some(pause) = lex.pause() {
        out.push(BenchCase::single(
            "media_pause_living",
            Category::Media,
            format!("{pause} {} {music_n}", r.living),
            exec(vec![StepExpect::intent("HassMediaPause").entity("media_player.living_music")]),
        ));
    } else {
        out.push(BenchCase::missing("media_pause_living", Category::Media, "VerbKind::Pause"));
    }

    if let Some(resume) = lex.resume() {
        out.push(BenchCase::single(
            "media_resume_living",
            Category::Media,
            format!("{resume} {} {music_n}", r.living),
            exec(vec![StepExpect::intent("HassMediaUnpause").entity("media_player.living_music")]),
        ));
    } else {
        out.push(BenchCase::missing("media_resume_living", Category::Media, "cues.playback_resume"));
    }

    if let Some(next) = lex.next_track() {
        out.push(BenchCase::single(
            "media_next_living",
            Category::Media,
            format!("{next} {} {music_n}", r.living),
            exec(vec![StepExpect::intent("HassMediaNext").entity("media_player.living_music")]),
        ));
    } else {
        out.push(BenchCase::missing("media_next_living", Category::Media, "VerbKind::Next"));
    }

    if let Some(mute) = lex.mute() {
        out.push(BenchCase::single(
            "media_mute_living",
            Category::Media,
            format!("{mute} {} {music_n}", r.living),
            exec(vec![StepExpect::intent("HassMediaPlayerMute").entity("media_player.living_music")]),
        ));
    } else {
        out.push(BenchCase::missing("media_mute_living", Category::Media, "VerbKind::Mute"));
    }

    if let Some(play) = lex.play() {
        out.push(BenchCase::single(
            "media_play_queen_living",
            Category::Media,
            format!("{play} Queen {} Sonos", r.living),
            exec(vec![StepExpect::intent("MassPlayMedia").entity("media_player.living_music").slot("search_query", "queen")]),
        ));
        out.push(BenchCase::single(
            "media_play_mozart_kitchen",
            Category::Media,
            format!("{play} Mozart {} Sonos", r.kitchen),
            exec(vec![StepExpect::intent("MassPlayMedia").entity("media_player.kitchen_music").slot("search_query", "mozart")]),
        ));
        out.push(
            BenchCase::single(
                "media_no_music_player",
                Category::Media,
                format!("{play} Queen"),
                exec(vec![StepExpect::intent("KlarNoMusicPlayer")]),
            )
            .with_no_music_home(),
        );
    } else {
        out.push(BenchCase::missing("media_play_queen_living", Category::Media, "VerbKind::Play"));
    }
}

fn timers(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let (Some(timer), Some(min)) = (lex.timer(), lex.minutes()) else {
        out.push(BenchCase::missing("timers_missing_vocab", Category::Timers, "nouns.timer_nouns/cues.minutes"));
        return;
    };
    let set = lex.set().or_else(|| lex.on());
    let Some(start) = set else {
        out.push(BenchCase::missing("timers_missing_start", Category::Timers, "VerbKind::Set/On"));
        return;
    };

    out.push(BenchCase::single(
        "timer_start_5m",
        Category::Timers,
        format!("{start} {timer} 5 {min}"),
        exec(vec![StepExpect::intent("HassStartTimer").slot("minutes", "5")]),
    ));
    out.push(BenchCase::single(
        "timer_start_15m",
        Category::Timers,
        format!("{start} {timer} 15 {min}"),
        exec(vec![StepExpect::intent("HassStartTimer").slot("minutes", "15")]),
    ));
    if let Some(five) = lex.number_word(5) {
        out.push(BenchCase::single(
            "timer_start_spoken_5m",
            Category::Timers,
            format!("{start} {timer} {five} {min}"),
            exec(vec![StepExpect::intent("HassStartTimer").slot("minutes", "5")]),
        ));
    } else {
        out.push(BenchCase::missing("timer_start_spoken_5m", Category::Timers, "maps.numbers[5]"));
    }
    if let Some(oven) = lex.oven() {
        out.push(BenchCase::single(
            "timer_start_named_oven",
            Category::Timers,
            format!("{start} {oven} {timer} 10 {min}"),
            exec(vec![StepExpect::intent("HassStartTimer").slot("minutes", "10")]),
        ));
    }
    if let Some(t_add) = lex.timer_add().or_else(|| lex.add()) {
        out.push(BenchCase::single(
            "timer_increase_3m",
            Category::Timers,
            format!("{t_add} 3 {min} {timer}"),
            exec(vec![StepExpect::intent("HassIncreaseTimer").slot("minutes", "3")]),
        ));
    } else {
        out.push(BenchCase::missing("timer_increase_3m", Category::Timers, "cues.timer_add"));
    }
    if let Some(t_rem) = lex.timer_remove() {
        out.push(BenchCase::single(
            "timer_decrease_2m",
            Category::Timers,
            format!("{t_rem} 2 {min} {timer}"),
            exec(vec![StepExpect::intent("HassDecreaseTimer").slot("minutes", "2")]),
        ));
    } else {
        out.push(BenchCase::missing("timer_decrease_2m", Category::Timers, "cues.timer_remove"));
    }
    if let Some(t_pause) = lex.timer_pause().or_else(|| lex.pause()) {
        out.push(BenchCase::single(
            "timer_pause",
            Category::Timers,
            format!("{t_pause} {timer}"),
            exec(vec![StepExpect::intent("HassPauseTimer")]),
        ));
    } else {
        out.push(BenchCase::missing("timer_pause", Category::Timers, "cues.timer_pause"));
    }
    if let Some(t_cancel) = lex.timer_cancel() {
        out.push(BenchCase::single(
            "timer_cancel",
            Category::Timers,
            format!("{t_cancel} {timer}"),
            exec(vec![StepExpect::intent("HassCancelTimer")]),
        ));
    } else {
        out.push(BenchCase::missing("timer_cancel", Category::Timers, "cues.timer_cancel"));
    }
}

fn lists(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let Some(list_n) = lex.list() else {
        out.push(BenchCase::missing("lists_missing_noun", Category::Lists, "nouns.list_nouns"));
        return;
    };
    let shop = lex.shopping().unwrap_or(list_n);
    if let Some(add) = lex.add() {
        out.push(BenchCase::single(
            "list_add_milk",
            Category::Lists,
            format!("{add} Milk {shop}"),
            exec(vec![StepExpect::any_intent(&["HassListAddItem", "HassShoppingListAddItem"]).slot("item", "milk")]),
        ));
        out.push(BenchCase::single(
            "list_add_coffee",
            Category::Lists,
            format!("{add} Coffee {shop}"),
            exec(vec![StepExpect::any_intent(&["HassListAddItem", "HassShoppingListAddItem"]).slot("item", "coffee")]),
        ));
    } else {
        out.push(BenchCase::missing("list_add_milk", Category::Lists, "VerbKind::Add"));
    }

    if let Some(done) = lex.list_complete() {
        out.push(BenchCase::single(
            "list_complete_bread",
            Category::Lists,
            format!("{done} Bread {shop}"),
            exec(vec![StepExpect::any_intent(&["HassListCompleteItem", "HassShoppingListCompleteItem"]).slot("item", "bread")]),
        ));
    } else {
        out.push(BenchCase::missing("list_complete_bread", Category::Lists, "cues.list_complete"));
    }

    if let Some(remove) = lex.list_remove().or_else(|| lex.stop()) {
        out.push(BenchCase::single(
            "list_remove_eggs",
            Category::Lists,
            format!("{remove} Eggs {shop}"),
            exec(vec![StepExpect::intent("HassListRemoveItem").slot("item", "eggs")]),
        ));
    } else {
        out.push(BenchCase::missing("list_remove_eggs", Category::Lists, "VerbKind::ListRemove"));
    }
}

fn calendar(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let Some(cal) = lex.calendar() else {
        out.push(BenchCase::missing("calendar_missing_noun", Category::Calendar, "nouns.calendar_nouns"));
        return;
    };
    if let Some(q) = lex.calendar_query().or_else(|| lex.query()) {
        out.push(BenchCase::single(
            "calendar_get_events",
            Category::Calendar,
            format!("{q} {cal}"),
            Expect::Execute {
                steps: vec![StepExpect::intent("KlarGetCalendarEvents")],
                forbid_entities: vec![],
                forbid_areas: vec![],
                require_speech: false,
            },
        ));
    } else {
        out.push(BenchCase::missing("calendar_get_events", Category::Calendar, "cues.calendar_query"));
    }

    if let (Some(create), Some(tomorrow)) = (lex.calendar_create(), lex.calendar_tomorrow()) {
        let when = lex.calendar_when().unwrap_or("");
        let phrase = if when.is_empty() {
            format!("{create} {cal} Dentist {tomorrow} 15")
        } else {
            format!("{create} {cal} Dentist {tomorrow} {when} 15")
        };
        out.push(BenchCase::single(
            "calendar_create_event",
            Category::Calendar,
            phrase,
            exec(vec![StepExpect::intent("KlarCreateCalendarEvent")]),
        ));
    } else {
        out.push(BenchCase::missing("calendar_create_event", Category::Calendar, "cues.calendar_create/calendar_tomorrow"));
    }

    if let Some(del) = lex.calendar_delete() {
        out.push(BenchCase::single(
            "calendar_delete_event",
            Category::Calendar,
            format!("{del} Dentist {cal}"),
            exec(vec![StepExpect::intent("KlarDeleteCalendarEvent")]),
        ));
    } else {
        out.push(BenchCase::missing("calendar_delete_event", Category::Calendar, "cues.calendar_delete"));
    }

    if let (Some(mv), Some(tomorrow)) = (lex.calendar_move(), lex.calendar_tomorrow()) {
        out.push(BenchCase::single(
            "calendar_move_event",
            Category::Calendar,
            format!("{mv} Dentist {tomorrow} 16 {cal}"),
            exec(vec![StepExpect::intent("KlarMoveCalendarEvent")]),
        ));
    } else {
        out.push(BenchCase::missing("calendar_move_event", Category::Calendar, "cues.calendar_move"));
    }
}

fn scenes_scripts(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let Some(on) = lex.on() else {
        out.push(BenchCase::missing("scenes_missing_on", Category::ScenesScripts, "VerbKind::On"));
        return;
    };
    let scene_n = lex.scene().unwrap_or("");
    out.push(BenchCase::single(
        "scene_activate_cinema",
        Category::ScenesScripts,
        if scene_n.is_empty() { format!("{on} Cinema") } else { format!("{on} {scene_n} Cinema") },
        exec(vec![StepExpect::intent("HassTurnOn").entity("scene.movie_night")]),
    ));
    out.push(BenchCase::single(
        "scene_activate_aurora",
        Category::ScenesScripts,
        if scene_n.is_empty() { format!("{on} Aurora") } else { format!("{on} {scene_n} Aurora") },
        exec(vec![StepExpect::intent("HassTurnOn").entity("scene.good_morning")]),
    ));
    out.push(BenchCase::single(
        "script_run_luna",
        Category::ScenesScripts,
        format!("{on} Luna"),
        exec(vec![StepExpect::intent("HassTurnOn").entity("script.good_night")]),
    ));
}

fn queries(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let Some(query) = lex.query() else {
        out.push(BenchCase::missing("queries_missing_query", Category::Queries, "cues.status_words/query"));
        return;
    };
    if let Some(light) = lex.light() {
        out.push(BenchCase::single(
            "query_light_kitchen",
            Category::Queries,
            format!("{query} {} {light}", r.kitchen),
            exec(vec![StepExpect::intent("HassGetState").area("kitchen").domain("light")]),
        ));
    }
    if let Some(cover) = lex.cover() {
        out.push(BenchCase::single(
            "query_cover_master",
            Category::Queries,
            format!("{query} {} {cover}", r.master_bedroom),
            exec(vec![StepExpect::intent("HassGetState").entity("cover.master_blinds")]),
        ));
    }
    if let Some(door) = lex.door() {
        out.push(BenchCase::single(
            "query_lock_entryway",
            Category::Queries,
            format!("{query} {} {door}", r.entryway),
            exec(vec![StepExpect::intent("HassGetState").area("entryway")]),
        ));
    }
    if let Some(window) = lex.window() {
        out.push(BenchCase::single(
            "query_window_living",
            Category::Queries,
            format!("{query} {} {window}", r.living),
            exec(vec![StepExpect::intent("HassGetState").entity("binary_sensor.living_window")]),
        ));
    } else {
        out.push(BenchCase::missing("query_window_living", Category::Queries, "cues.window_words"));
    }
    if let Some(fan) = lex.fan() {
        out.push(BenchCase::single(
            "query_fan_master",
            Category::Queries,
            format!("{query} {} {fan}", r.master_bedroom),
            exec(vec![StepExpect::intent("HassGetState").entity("fan.master_fan")]),
        ));
    }
    if let Some(vac) = lex.vacuum() {
        out.push(BenchCase::single(
            "query_vacuum_robot",
            Category::Queries,
            format!("{query} {vac}"),
            exec(vec![StepExpect::intent("HassGetState").entity("vacuum.robot")]),
        ));
    }
}

fn multi_clause(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(on), Some(off), Some(light), Some(and)) = (lex.on(), lex.off(), lex.light(), lex.and_word()) else {
        out.push(BenchCase::missing("multi_missing_vocab", Category::MultiClause, "on/off/light/and"));
        return;
    };

    out.push(BenchCase::single(
        "multi_two_rooms_on",
        Category::MultiClause,
        format!("{on} {} {light} {and} {on} {} {light}", r.living, r.kitchen),
        exec(vec![
            StepExpect::intent("HassTurnOn").area("living").domain("light"),
            StepExpect::intent("HassTurnOn").area("kitchen").domain("light"),
        ]),
    ));
    out.push(BenchCase::single(
        "multi_two_rooms_off",
        Category::MultiClause,
        format!("{off} {} {light} {and} {off} {} {light}", r.office, r.hallway),
        exec(vec![
            StepExpect::intent("HassTurnOff").area("office").domain("light"),
            StepExpect::intent("HassTurnOff").area("hallway").domain("light"),
        ]),
    ));
    out.push(BenchCase::single(
        "multi_mixed_on_off",
        Category::MultiClause,
        format!("{on} {} {light} {and} {off} {} {light}", r.living, r.kitchen),
        exec(vec![
            StepExpect::intent("HassTurnOn").area("living").domain("light"),
            StepExpect::intent("HassTurnOff").area("kitchen").domain("light"),
        ]),
    ));
    out.push(BenchCase::single(
        "multi_three_rooms_off",
        Category::MultiClause,
        format!("{off} {} {light}, {off} {} {light} {and} {off} {} {light}", r.living, r.office, r.garden),
        exec(vec![
            StepExpect::intent("HassTurnOff").area("living").domain("light"),
            StepExpect::intent("HassTurnOff").area("office").domain("light"),
            StepExpect::intent("HassTurnOff").area("garden").domain("light"),
        ]),
    ));
    if let (Some(open), Some(cover)) = (lex.open(), lex.cover()) {
        out.push(BenchCase::single(
            "multi_cross_domain_cover_and_light",
            Category::MultiClause,
            format!("{open} {} {cover} {and} {on} {} {light}", r.living, r.office),
            exec(vec![
                StepExpect::intent("HassTurnOn").entity("cover.living_blinds"),
                StepExpect::intent("HassTurnOn").area("office").domain("light"),
            ]),
        ));
    }
}
