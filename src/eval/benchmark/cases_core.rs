//! Core smart-home domain benchmark cases:
//! Lights, Floors, Exceptions, Covers, Climate, Fans, Locks, Switches, Vacuum.

use super::lexicon::LocaleLex;
use super::oracle::{BenchCase, Expect, StepExpect, Turn};
use super::Category;

pub fn build_core_cases(lex: &LocaleLex) -> Vec<BenchCase> {
    let mut out = Vec::new();
    lights(lex, &mut out);
    floors(lex, &mut out);
    exceptions(lex, &mut out);
    covers(lex, &mut out);
    climate(lex, &mut out);
    fans(lex, &mut out);
    locks(lex, &mut out);
    switches(lex, &mut out);
    vacuum(lex, &mut out);
    out
}

fn exec(steps: Vec<StepExpect>) -> Expect {
    Expect::Execute { steps, forbid_entities: vec![], forbid_areas: vec![], require_speech: true }
}

fn lights(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let Some(on) = lex.on() else {
        out.push(BenchCase::missing("lights_missing_on", Category::Lights, "VerbKind::On"));
        return;
    };
    let Some(off) = lex.off() else {
        out.push(BenchCase::missing("lights_missing_off", Category::Lights, "VerbKind::Off"));
        return;
    };
    let Some(light) = lex.light() else {
        out.push(BenchCase::missing("lights_missing_noun", Category::Lights, "nouns.light_nouns"));
        return;
    };

    // Area ON & OFF across diverse rooms (1-word, 2-word, all 3 floors)
    let room_pairs: [(&str, &str); 10] = [
        ("living", r.living),
        ("kitchen", r.kitchen),
        ("master_bedroom", r.master_bedroom),
        ("office", r.office),
        ("garage", r.garage),
        ("hallway", r.hallway),
        ("garden", r.garden),
        ("basement", r.basement),
        ("entryway", r.entryway),
        ("main_bath", r.main_bath),
    ];
    for (area_id, room_name) in room_pairs {
        out.push(BenchCase::single(
            format!("light_on_{area_id}"),
            Category::Lights,
            format!("{on} {room_name} {light}"),
            exec(vec![StepExpect::intent("HassTurnOn").area(area_id).domain("light")]),
        ));
        out.push(BenchCase::single(
            format!("light_off_{area_id}"),
            Category::Lights,
            format!("{off} {room_name} {light}"),
            exec(vec![StepExpect::intent("HassTurnOff").area(area_id).domain("light")]),
        ));
    }

    // Fixture-specific lights
    if let Some(island) = lex.island() {
        out.push(BenchCase::single(
            "light_fixture_kitchen_island_on",
            Category::Lights,
            format!("{on} {} {island}", r.kitchen),
            exec(vec![StepExpect::intent("HassTurnOn").entity("light.kitchen_island")]),
        ));
    } else {
        out.push(BenchCase::missing("light_fixture_kitchen_island_on", Category::Lights, "fixtures.island"));
    }
    if let Some(lamp) = lex.lamp() {
        out.push(BenchCase::single(
            "light_fixture_living_lamp_off",
            Category::Lights,
            format!("{off} {} {lamp}", r.living),
            exec(vec![StepExpect::intent("HassTurnOff").entity("light.living_lamp")]),
        ));
    } else {
        out.push(BenchCase::missing("light_fixture_living_lamp_off", Category::Lights, "fixtures.lamp_fixture"));
    }
    if let (Some(bedside), Some(left)) = (lex.bedside(), lex.left()) {
        out.push(BenchCase::single(
            "light_fixture_bedside_left_on",
            Category::Lights,
            format!("{on} {} {bedside} {left}", r.master_bedroom),
            exec(vec![StepExpect::intent("HassTurnOn").entity("light.master_bedside_left")]),
        ));
    } else {
        out.push(BenchCase::missing("light_fixture_bedside_left_on", Category::Lights, "fixtures.bedside/left"));
    }

    // Brightness absolute + spoken native number word
    if let (Some(set), Some(pct)) = (lex.set(), lex.percent()) {
        out.push(BenchCase::single(
            "light_brightness_living_50",
            Category::Lights,
            format!("{set} {} {light} 50 {pct}", r.living),
            exec(vec![StepExpect::intent("HassLightSet").area("living").slot("brightness", "50")]),
        ));
        out.push(BenchCase::single(
            "light_brightness_office_80",
            Category::Lights,
            format!("{set} {} {light} 80 {pct}", r.office),
            exec(vec![StepExpect::intent("HassLightSet").area("office").slot("brightness", "80")]),
        ));
        if let Some(twenty) = lex.number_word(20) {
            out.push(BenchCase::single(
                "light_brightness_spoken_20",
                Category::Lights,
                format!("{set} {} {light} {twenty} {pct}", r.kitchen),
                exec(vec![StepExpect::intent("HassLightSet").area("kitchen").slot("brightness", "20")]),
            ));
        } else {
            out.push(BenchCase::missing("light_brightness_spoken_20", Category::Lights, "maps.numbers[20]"));
        }
    } else {
        out.push(BenchCase::missing("light_brightness_living_50", Category::Lights, "VerbKind::Set/Percent"));
    }

    // Native colors
    if let Some(set) = lex.set() {
        for canonical in ["red", "blue", "green", "white"] {
            if let Some(word) = lex.color(canonical) {
                out.push(BenchCase::single(
                    format!("light_color_{canonical}"),
                    Category::Lights,
                    format!("{set} {} {light} {word}", r.living),
                    exec(vec![StepExpect::intent("HassLightSet").area("living").slot("color", canonical)]),
                ));
            } else {
                out.push(BenchCase::missing(format!("light_color_{canonical}"), Category::Lights, format!("maps.colors[{canonical}]")));
            }
        }
    }

    // All lights ON & OFF
    if let Some(all) = lex.all_word() {
        out.push(BenchCase::single(
            "light_all_on",
            Category::Lights,
            format!("{on} {all} {light}"),
            exec(vec![StepExpect::intent("HassTurnOn").domain("light")]),
        ));
        out.push(BenchCase::single(
            "light_all_off",
            Category::Lights,
            format!("{off} {all} {light}"),
            exec(vec![StepExpect::intent("HassTurnOff").domain("light")]),
        ));
    } else {
        out.push(BenchCase::missing("light_all_off", Category::Lights, "talk.all_words"));
    }

    // Toggle light
    if let Some(toggle) = lex.toggle() {
        out.push(BenchCase::single(
            "light_toggle_office",
            Category::Lights,
            format!("{toggle} {} {light}", r.office),
            exec(vec![StepExpect::intent("HassToggle").area("office").domain("light")]),
        ));
    } else {
        out.push(BenchCase::missing("light_toggle_office", Category::Lights, "VerbKind::Toggle"));
    }
}

fn floors(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(on), Some(off), Some(light)) = (lex.on(), lex.off(), lex.light()) else {
        out.push(BenchCase::missing("floors_missing_vocab", Category::Floors, "on/off/light"));
        return;
    };
    out.push(BenchCase::single(
        "floor_upper_lights_off",
        Category::Floors,
        format!("{off} {} {light}", r.upper_floor),
        exec(vec![StepExpect::intent("HassTurnOff").domain("light").slot("floor", "upper")]),
    ));
    out.push(BenchCase::single(
        "floor_ground_lights_on",
        Category::Floors,
        format!("{on} {} {light}", r.ground_floor),
        exec(vec![StepExpect::intent("HassTurnOn").domain("light").slot("floor", "ground")]),
    ));
}

fn exceptions(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(on), Some(off), Some(light), Some(all), Some(except)) = (lex.on(), lex.off(), lex.light(), lex.all_word(), lex.except_word())
    else {
        out.push(BenchCase::missing("exceptions_missing_vocab", Category::Exceptions, "talk.all_words/except_words"));
        return;
    };
    out.push(BenchCase::single(
        "except_all_lights_off_but_kitchen",
        Category::Exceptions,
        format!("{off} {all} {light} {except} {}", r.kitchen),
        Expect::Execute {
            steps: vec![
                StepExpect::intent("HassTurnOff").area("living").domain("light"),
                StepExpect::intent("HassTurnOff").area("office").domain("light"),
            ],
            forbid_entities: vec!["light.kitchen_ceiling".into(), "light.kitchen_island".into()],
            forbid_areas: vec!["kitchen".into()],
            require_speech: true,
        },
    ));
    out.push(BenchCase::single(
        "except_all_lights_on_but_garden",
        Category::Exceptions,
        format!("{on} {all} {light} {except} {}", r.garden),
        Expect::Execute {
            steps: vec![
                StepExpect::intent("HassTurnOn").area("living").domain("light"),
                StepExpect::intent("HassTurnOn").area("kitchen").domain("light"),
            ],
            forbid_entities: vec!["light.garden".into()],
            forbid_areas: vec!["garden".into()],
            require_speech: true,
        },
    ));
    if let Some(island) = lex.island() {
        out.push(BenchCase::single(
            "except_all_lights_off_but_island",
            Category::Exceptions,
            format!("{off} {all} {light} {except} {} {island}", r.kitchen),
            Expect::Execute {
                steps: vec![
                    StepExpect::intent("HassTurnOff").area("living").domain("light"),
                    StepExpect::intent("HassTurnOff").entity("light.kitchen_ceiling"),
                ],
                forbid_entities: vec!["light.kitchen_island".into()],
                forbid_areas: vec![],
                require_speech: true,
            },
        ));
    }
    if let Some(and) = lex.and_word() {
        out.push(BenchCase::single(
            "except_all_lights_off_but_two_rooms",
            Category::Exceptions,
            format!("{off} {all} {light} {except} {} {and} {}", r.kitchen, r.office),
            Expect::Execute {
                steps: vec![
                    StepExpect::intent("HassTurnOff").area("living").domain("light"),
                    StepExpect::intent("HassTurnOff").area("hallway").domain("light"),
                ],
                forbid_entities: vec![],
                forbid_areas: vec!["kitchen".into(), "office".into()],
                require_speech: true,
            },
        ));
    }
}

fn covers(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(open), Some(close), Some(cover)) = (lex.open(), lex.close(), lex.cover()) else {
        out.push(BenchCase::missing("covers_missing_vocab", Category::Covers, "open/close/cover"));
        return;
    };

    // Open blinds -> Execute directly
    out.push(BenchCase::single(
        "cover_open_living",
        Category::Covers,
        format!("{open} {} {cover}", r.living),
        exec(vec![StepExpect::intent("HassTurnOn").entity("cover.living_blinds")]),
    ));
    out.push(BenchCase::single(
        "cover_open_master",
        Category::Covers,
        format!("{open} {} {cover}", r.master_bedroom),
        exec(vec![StepExpect::intent("HassTurnOn").entity("cover.master_blinds")]),
    ));

    // Close blinds -> Risky Confirm -> native yes -> Execute!
    if let Some(yes) = lex.yes() {
        out.push(BenchCase::multi(
            "cover_close_confirm_yes",
            Category::Covers,
            vec![
                Turn { text: format!("{close} {} {cover}", r.living), expect: Expect::Confirm },
                Turn { text: yes.into(), expect: exec(vec![StepExpect::intent("HassTurnOff").entity("cover.living_blinds")]) },
            ],
        ));
    } else {
        out.push(BenchCase::missing("cover_close_confirm_yes", Category::Covers, "answers.yes"));
    }

    // Close blinds -> Risky Confirm -> native no -> Reject!
    if let Some(no) = lex.no() {
        out.push(BenchCase::multi(
            "cover_close_confirm_no",
            Category::Covers,
            vec![
                Turn { text: format!("{close} {} {cover}", r.master_bedroom), expect: Expect::Confirm },
                Turn { text: no.into(), expect: Expect::Reject { briefing_cleared: false } },
            ],
        ));
    } else {
        out.push(BenchCase::missing("cover_close_confirm_no", Category::Covers, "answers.no"));
    }

    // Cover set position (risky on covers -> Confirm -> yes -> Execute)
    if let (Some(set), Some(pct), Some(yes)) = (lex.set(), lex.percent(), lex.yes()) {
        out.push(BenchCase::multi(
            "cover_position_living_50",
            Category::Covers,
            vec![
                Turn { text: format!("{set} {} {cover} 50 {pct}", r.living), expect: Expect::Confirm },
                Turn {
                    text: yes.into(),
                    expect: exec(vec![StepExpect::intent("HassSetPosition").entity("cover.living_blinds").slot("position", "50")]),
                },
            ],
        ));
    } else {
        out.push(BenchCase::missing("cover_position_living_50", Category::Covers, "set/percent/answers.yes"));
    }

    // Cover stop moving
    if let Some(stop) = lex.stop() {
        out.push(BenchCase::single(
            "cover_stop_living",
            Category::Covers,
            format!("{stop} {} {cover}", r.living),
            exec(vec![StepExpect::intent("HassStopMoving").entity("cover.living_blinds")]),
        ));
    } else {
        out.push(BenchCase::missing("cover_stop_living", Category::Covers, "VerbKind::Stop"));
    }

    // Garage door open -> Risky entrance Confirm -> yes -> Execute
    if let Some(yes) = lex.yes() {
        let garage = lex.garage_word().unwrap_or(r.garage);
        out.push(BenchCase::multi(
            "cover_garage_door_open_confirm",
            Category::Covers,
            vec![
                Turn { text: format!("{open} {garage} {cover}"), expect: Expect::Confirm },
                Turn { text: yes.into(), expect: exec(vec![StepExpect::intent("HassTurnOn").entity("cover.garage_door")]) },
            ],
        ));
    } else {
        out.push(BenchCase::missing("cover_garage_door_open_confirm", Category::Covers, "answers.yes"));
    }
}

fn climate(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(set), Some(climate)) = (lex.set(), lex.climate()) else {
        out.push(BenchCase::missing("climate_missing_vocab", Category::Climate, "set/climate"));
        return;
    };
    out.push(BenchCase::single(
        "climate_set_living_21",
        Category::Climate,
        format!("{set} {} {climate} 21", r.living),
        exec(vec![StepExpect::intent("HassClimateSetTemperature").entity("climate.ground_thermostat").slot("temperature", "21")]),
    ));
    out.push(BenchCase::single(
        "climate_set_master_19",
        Category::Climate,
        format!("{set} {} {climate} 19", r.master_bedroom),
        exec(vec![StepExpect::intent("HassClimateSetTemperature").entity("climate.upper_thermostat").slot("temperature", "19")]),
    ));
    if let Some(twenty) = lex.number_word(20) {
        out.push(BenchCase::single(
            "climate_set_office_spoken_20",
            Category::Climate,
            format!("{set} {} {climate} {twenty}", r.office),
            exec(vec![StepExpect::intent("HassClimateSetTemperature").entity("climate.office_thermostat").slot("temperature", "20")]),
        ));
    } else {
        out.push(BenchCase::missing("climate_set_office_spoken_20", Category::Climate, "maps.numbers[20]"));
    }
    if let Some(query) = lex.query() {
        out.push(BenchCase::single(
            "climate_get_living",
            Category::Climate,
            format!("{query} {climate} {}", r.living),
            exec(vec![StepExpect::any_intent(&["HassClimateGetTemperature", "HassGetState"]).area("living")]),
        ));
    } else {
        out.push(BenchCase::missing("climate_get_living", Category::Climate, "query"));
    }
}

fn fans(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(on), Some(off), Some(fan)) = (lex.on(), lex.off(), lex.fan()) else {
        out.push(BenchCase::missing("fans_missing_vocab", Category::Fans, "on/off/fan"));
        return;
    };
    out.push(BenchCase::single(
        "fan_on_family",
        Category::Fans,
        format!("{on} {} {fan}", r.family_room),
        exec(vec![StepExpect::intent("HassTurnOn").entity("fan.family_fan")]),
    ));
    out.push(BenchCase::single(
        "fan_off_master",
        Category::Fans,
        format!("{off} {} {fan}", r.master_bedroom),
        exec(vec![StepExpect::intent("HassTurnOff").entity("fan.master_fan")]),
    ));
    if let (Some(set), Some(pct)) = (lex.set(), lex.percent()) {
        out.push(BenchCase::single(
            "fan_speed_master_60",
            Category::Fans,
            format!("{set} {} {fan} 60 {pct}", r.master_bedroom),
            exec(vec![StepExpect::intent("HassFanSetSpeed").entity("fan.master_fan").slot("percentage", "60")]),
        ));
    } else {
        out.push(BenchCase::missing("fan_speed_master_60", Category::Fans, "set/percent"));
    }
}

fn locks(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(lock_v), Some(unlock_v), Some(door), Some(lock_n), Some(yes), Some(no)) =
        (lex.lock_verb(), lex.unlock_verb(), lex.door(), lex.lock_noun(), lex.yes(), lex.no())
    else {
        out.push(BenchCase::missing("locks_missing_vocab", Category::Locks, "lock/unlock/door/lock_noun/answers"));
        return;
    };
    out.push(BenchCase::multi(
        "lock_front_door_confirm_yes",
        Category::Locks,
        vec![
            Turn { text: format!("{lock_v} {} {door}", r.entryway), expect: Expect::Confirm },
            Turn { text: yes.into(), expect: exec(vec![StepExpect::intent("HassTurnOn").entity("lock.front_door")]) },
        ],
    ));
    out.push(BenchCase::multi(
        "unlock_front_door_confirm_yes",
        Category::Locks,
        vec![
            Turn { text: format!("{unlock_v} {} {door}", r.entryway), expect: Expect::Confirm },
            Turn { text: yes.into(), expect: exec(vec![StepExpect::intent("HassTurnOff").entity("lock.front_door")]) },
        ],
    ));
    out.push(BenchCase::multi(
        "unlock_garage_lock_confirm_no",
        Category::Locks,
        vec![
            Turn { text: format!("{unlock_v} {} {lock_n}", r.garage), expect: Expect::Confirm },
            Turn { text: no.into(), expect: Expect::Reject { briefing_cleared: false } },
        ],
    ));
}

fn switches(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let r = &lex.rooms;
    let (Some(on), Some(off)) = (lex.on(), lex.off()) else {
        out.push(BenchCase::missing("switches_missing_vocab", Category::Switches, "on/off"));
        return;
    };
    out.push(BenchCase::single(
        "switch_coffee_maker_on",
        Category::Switches,
        format!("{on} {} Espresso", r.kitchen),
        exec(vec![StepExpect::intent("HassTurnOn").entity("switch.coffee_maker")]),
    ));
    out.push(BenchCase::single(
        "switch_dishwasher_off",
        Category::Switches,
        format!("{off} {} Bosch", r.kitchen),
        exec(vec![StepExpect::intent("HassTurnOff").entity("switch.dishwasher")]),
    ));
    if let Some(washer) = lex.laundry_machine() {
        out.push(BenchCase::single(
            "switch_washer_on",
            Category::Switches,
            format!("{on} {} {washer}", r.laundry),
            exec(vec![StepExpect::intent("HassTurnOn").entity("switch.washing_machine")]),
        ));
    }
    if let Some(tv) = lex.tv() {
        out.push(BenchCase::single(
            "switch_tv_living_on",
            Category::Switches,
            format!("{on} {} {tv}", r.living),
            exec(vec![StepExpect::intent("HassTurnOn").entity("media_player.living_tv")]),
        ));
        out.push(BenchCase::single(
            "switch_tv_family_off",
            Category::Switches,
            format!("{off} {} {tv}", r.family_room),
            exec(vec![StepExpect::intent("HassTurnOff").entity("media_player.family_tv")]),
        ));
    } else {
        out.push(BenchCase::missing("switch_tv_living_on", Category::Switches, "cues.tv_words"));
    }
}

fn vacuum(lex: &LocaleLex, out: &mut Vec<BenchCase>) {
    let (Some(on), Some(vac)) = (lex.on(), lex.vacuum()) else {
        out.push(BenchCase::missing("vacuum_missing_vocab", Category::Vacuum, "on/vacuum"));
        return;
    };
    out.push(BenchCase::single(
        "vacuum_start",
        Category::Vacuum,
        format!("{on} {vac}"),
        exec(vec![StepExpect::intent("HassVacuumStart").entity("vacuum.robot")]),
    ));
    if let Some(dock) = lex.dock() {
        out.push(BenchCase::single(
            "vacuum_return_to_base",
            Category::Vacuum,
            format!("{dock} {vac}"),
            exec(vec![StepExpect::intent("HassVacuumReturnToBase").entity("vacuum.robot")]),
        ));
    } else {
        out.push(BenchCase::missing("vacuum_return_to_base", Category::Vacuum, "VerbKind::Dock"));
    }
}
