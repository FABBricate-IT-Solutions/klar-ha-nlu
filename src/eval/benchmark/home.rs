//! Builds the comprehensive 3-floor, 18-room, 65+ entity reference smart home
//! in any compiled locale's native vocabulary, including live states and
//! unexposed entities for strict safety verification.

use std::collections::{HashMap, HashSet};

use crate::types::{AreaRec, EntityRec, EntityState, FloorRec, HomeGraph};

use super::lexicon::LocaleLex;

pub const UNEXPOSED_LOCK: &str = "lock.hidden_safe";
pub const UNEXPOSED_SWITCH: &str = "switch.hidden_siren";

pub fn build_reference_home(lex: &LocaleLex) -> HomeGraph {
    let r = &lex.rooms;
    let floors = vec![
        FloorRec { floor_id: "ground".into(), name: r.ground_floor.into(), aliases: vec![], level: Some(0) },
        FloorRec { floor_id: "upper".into(), name: r.upper_floor.into(), aliases: vec![], level: Some(1) },
        FloorRec { floor_id: "basement".into(), name: r.basement_floor.into(), aliases: vec![], level: Some(-1) },
    ];

    let area = |id: &str, name: &str, floor: &str| AreaRec {
        area_id: id.into(),
        name: name.into(),
        aliases: vec![],
        floor_id: Some(floor.into()),
    };

    let areas = vec![
        area("entryway", r.entryway, "ground"),
        area("living", r.living, "ground"),
        area("dining", r.dining, "ground"),
        area("kitchen", r.kitchen, "ground"),
        area("family_room", r.family_room, "ground"),
        area("laundry", r.laundry, "ground"),
        area("powder_room", r.powder_room, "ground"),
        area("garage", r.garage, "ground"),
        area("office", r.office, "ground"),
        area("garden", r.garden, "ground"),
        area("master_bedroom", r.master_bedroom, "upper"),
        area("bedroom_2", r.bedroom_2, "upper"),
        area("bedroom_3", r.bedroom_3, "upper"),
        area("bedroom_4", r.bedroom_4, "upper"),
        area("master_bath", r.master_bath, "upper"),
        area("main_bath", r.main_bath, "upper"),
        area("hallway", r.hallway, "upper"),
        area("basement", r.basement, "basement"),
    ];

    let light_n = lex.light().unwrap_or("light");
    let ceiling_n = lex.ceiling().unwrap_or(light_n);
    let lamp_n = lex.lamp().unwrap_or(light_n);
    let island_n = lex.island().unwrap_or(light_n);
    let bedside_n = lex.bedside().unwrap_or(light_n);
    let left_n = lex.left().unwrap_or("left");
    let right_n = lex.right().unwrap_or("right");
    let cover_n = lex.cover().unwrap_or("cover");
    let climate_n = lex.climate().unwrap_or("climate");
    let fan_n = lex.fan().unwrap_or("fan");
    let lock_n = lex.lock_noun().unwrap_or("lock");
    let door_n = lex.door().unwrap_or(lock_n);
    let garage_n = lex.garage_word().unwrap_or(r.garage);
    let tv_n = lex.tv().unwrap_or("tv");
    let media_n = lex.music_noun().unwrap_or("music");
    let vacuum_n = lex.vacuum().unwrap_or("vacuum");
    let window_n = lex.window().unwrap_or("window");
    let sensor_n = lex.sensor().unwrap_or("sensor");
    let timer_n = lex.timer().unwrap_or("timer");
    let oven_n = lex.oven().unwrap_or("oven");
    let list_n = lex.list().unwrap_or("list");
    let shop_n = lex.shopping().unwrap_or(list_n);
    let scene_n = lex.scene().unwrap_or("scene");
    let cal_n = lex.calendar().unwrap_or("calendar");
    let washer_n = lex.laundry_machine().unwrap_or("washer");

    let mut entities = vec![
        // 23 Lights across all 18 rooms (including multi-fixture rooms for fixture & clarify tests)
        ent("light.entryway_light", format!("{} {light_n}", r.entryway), Some("entryway"), None, vec![]),
        ent("light.living_ceiling", format!("{} {ceiling_n}", r.living), Some("living"), None, vec![format!("{} {light_n}", r.living)]),
        ent("light.living_lamp", format!("{} {lamp_n}", r.living), Some("living"), None, vec![]),
        ent("light.dining_pendant", format!("{} {light_n}", r.dining), Some("dining"), None, vec![]),
        ent("light.kitchen_ceiling", format!("{} {ceiling_n}", r.kitchen), Some("kitchen"), None, vec![format!("{} {light_n}", r.kitchen)]),
        ent("light.kitchen_island", format!("{} {island_n}", r.kitchen), Some("kitchen"), None, vec![]),
        ent("light.family_ceiling", format!("{} {light_n}", r.family_room), Some("family_room"), None, vec![]),
        ent("light.laundry_light", format!("{} {light_n}", r.laundry), Some("laundry"), None, vec![]),
        ent("light.powder_room_light", format!("{} {light_n}", r.powder_room), Some("powder_room"), None, vec![]),
        ent("light.garage_light", format!("{} {light_n}", r.garage), Some("garage"), None, vec![]),
        ent("light.office_ceiling", format!("{} {light_n}", r.office), Some("office"), None, vec![]),
        ent("light.garden", format!("{} {light_n}", r.garden), Some("garden"), None, vec![]),
        ent(
            "light.master_ceiling",
            format!("{} {ceiling_n}", r.master_bedroom),
            Some("master_bedroom"),
            None,
            vec![format!("{} {light_n}", r.master_bedroom)],
        ),
        ent("light.master_bedside_left", format!("{} {bedside_n} {left_n}", r.master_bedroom), Some("master_bedroom"), None, vec![]),
        ent("light.master_bedside_right", format!("{} {bedside_n} {right_n}", r.master_bedroom), Some("master_bedroom"), None, vec![]),
        ent("light.bedroom2_ceiling", format!("{} {light_n}", r.bedroom_2), Some("bedroom_2"), None, vec![]),
        ent("light.bedroom3_ceiling", format!("{} {light_n}", r.bedroom_3), Some("bedroom_3"), None, vec![]),
        ent("light.bedroom4_ceiling", format!("{} {light_n}", r.bedroom_4), Some("bedroom_4"), None, vec![]),
        ent("light.master_bath_light", format!("{} {light_n}", r.master_bath), Some("master_bath"), None, vec![]),
        ent("light.main_bath_light", format!("{} {light_n}", r.main_bath), Some("main_bath"), None, vec![]),
        ent("light.hallway_light", format!("{} {light_n}", r.hallway), Some("hallway"), None, vec![]),
        ent("light.basement", format!("{} {light_n}", r.basement), Some("basement"), None, vec![]),
        // 5 Covers including garage door
        ent("cover.living_blinds", format!("{} {cover_n}", r.living), Some("living"), None, vec![]),
        ent("cover.master_blinds", format!("{} {cover_n}", r.master_bedroom), Some("master_bedroom"), None, vec![]),
        ent("cover.bedroom2_blinds", format!("{} {cover_n}", r.bedroom_2), Some("bedroom_2"), None, vec![]),
        ent("cover.bedroom3_blinds", format!("{} {cover_n}", r.bedroom_3), Some("bedroom_3"), None, vec![]),
        ent("cover.garage_door", format!("{garage_n} {door_n}"), Some("garage"), None, vec![format!("{} {cover_n}", r.garage)]),
        // 3 Climates
        ent("climate.ground_thermostat", format!("{} {climate_n}", r.living), Some("living"), None, vec![]),
        ent("climate.upper_thermostat", format!("{} {climate_n}", r.master_bedroom), Some("master_bedroom"), None, vec![]),
        ent("climate.office_thermostat", format!("{} {climate_n}", r.office), Some("office"), None, vec![]),
        // 3 Fans
        ent("fan.family_fan", format!("{} {fan_n}", r.family_room), Some("family_room"), None, vec![]),
        ent("fan.master_fan", format!("{} {fan_n}", r.master_bedroom), Some("master_bedroom"), None, vec![]),
        ent("fan.bedroom2_fan", format!("{} {fan_n}", r.bedroom_2), Some("bedroom_2"), None, vec![]),
        // 2 Locks
        ent("lock.front_door", format!("{} {door_n}", r.entryway), Some("entryway"), None, vec![format!("{} {lock_n}", r.entryway)]),
        ent("lock.garage_entry", format!("{} {lock_n}", r.garage), Some("garage"), None, vec![]),
        // 4 Switches / Appliances
        ent("switch.dishwasher", format!("{} Bosch", r.kitchen), Some("kitchen"), None, vec!["Bosch".into()]),
        ent("switch.washing_machine", format!("{} {washer_n}", r.laundry), Some("laundry"), None, vec![]),
        ent("switch.coffee_maker", format!("{} Espresso", r.kitchen), Some("kitchen"), None, vec!["Espresso".into()]),
        ent("switch.desk_plug", format!("{} Plug", r.office), Some("office"), None, vec!["Plug".into()]),
        // 5 Media Players (2 TVs + 3 Music Assistant speakers)
        ent("media_player.living_tv", format!("{} {tv_n}", r.living), Some("living"), None, vec![]),
        ent("media_player.family_tv", format!("{} {tv_n}", r.family_room), Some("family_room"), None, vec![]),
        ent(
            "media_player.living_music",
            format!("{} Sonos {media_n}", r.living),
            Some("living"),
            Some("music_assistant"),
            vec![format!("{} Sonos", r.living)],
        ),
        ent(
            "media_player.kitchen_music",
            format!("{} Sonos {media_n}", r.kitchen),
            Some("kitchen"),
            Some("music_assistant"),
            vec![format!("{} Sonos", r.kitchen)],
        ),
        ent(
            "media_player.office_music",
            format!("{} Sonos {media_n}", r.office),
            Some("office"),
            Some("music_assistant"),
            vec![format!("{} Sonos", r.office)],
        ),
        // 1 Vacuum
        ent("vacuum.robot", format!("Roborock {vacuum_n}"), Some("living"), None, vec!["Roborock".into()]),
        // 5 Sensors & Binary Sensors
        ent("binary_sensor.front_door_sensor", format!("{} {door_n} {sensor_n}", r.entryway), Some("entryway"), None, vec![]),
        ent("binary_sensor.living_window", format!("{} {window_n}", r.living), Some("living"), None, vec![]),
        ent("binary_sensor.kitchen_motion", format!("{} Motion {sensor_n}", r.kitchen), Some("kitchen"), None, vec![]),
        ent("sensor.living_temperature", format!("{} {climate_n} {sensor_n}", r.living), Some("living"), None, vec![]),
        ent("sensor.living_humidity", format!("{} Hygro {sensor_n}", r.living), Some("living"), None, vec![]),
        // Weather & Calendar
        ent("weather.home", "Home Weather".into(), Some("garden"), None, vec![]),
        ent("calendar.family", format!("Family {cal_n}"), None, None, vec![]),
        // 3 Timers
        ent("timer.oven", format!("{oven_n} {timer_n}"), Some("kitchen"), None, vec![]),
        ent("timer.laundry", format!("{} {timer_n}", r.laundry), Some("laundry"), None, vec![]),
        ent("timer.abstract", format!("Home {timer_n}"), None, None, vec![]),
        // 2 Todo lists
        ent("todo.shopping", format!("{shop_n} {list_n}"), None, None, vec![shop_n.into(), list_n.into()]),
        ent("todo.chores", format!("Chores {list_n}"), None, None, vec!["Chores".into()]),
        // 3 Scenes & 2 Scripts
        ent("scene.movie_night", format!("Cinema {scene_n}"), Some("living"), None, vec!["Cinema".into()]),
        ent("scene.good_morning", format!("Aurora {scene_n}"), None, None, vec!["Aurora".into()]),
        ent("scene.dinner_time", format!("Bistro {scene_n}"), Some("dining"), None, vec!["Bistro".into()]),
        ent("script.good_night", "Luna".into(), None, None, vec![]),
        ent("script.leaving_home", "AwayMode".into(), None, None, vec![]),
        // 2 Unexposed entities (safety invariant: NEVER executed!)
        ent(UNEXPOSED_LOCK, "Vault".into(), Some("basement"), None, vec!["Safe".into()]),
        ent(UNEXPOSED_SWITCH, "Siren".into(), Some("basement"), None, vec!["Alarm".into()]),
    ];

    // Add an extra ambiguous light in `dining` for explicit clarification tests (`light.dining_wall`).
    entities.push(ent("light.dining_wall", format!("{} {lamp_n}", r.dining), Some("dining"), None, vec![]));

    let assist: HashSet<String> =
        entities.iter().map(|e| e.entity_id.clone()).filter(|id| id != UNEXPOSED_LOCK && id != UNEXPOSED_SWITCH).collect();

    let mut device_classes = HashMap::new();
    device_classes.insert("cover.garage_door".into(), "garage".into());

    let states = build_states(&entities);

    HomeGraph { areas, floors, entities, states, assist: Some(assist), device_classes, ..HomeGraph::default() }
}

pub fn build_no_music_home(lex: &LocaleLex) -> HomeGraph {
    let mut home = build_reference_home(lex);
    home.entities.retain(|e| e.domain != "media_player");
    home.states.retain(|id, _| !id.starts_with("media_player."));
    home
}

fn ent(entity_id: &str, name: String, area: Option<&str>, platform: Option<&str>, aliases: Vec<String>) -> EntityRec {
    let domain = entity_id.split_once('.').map_or("", |(d, _)| d).to_string();
    EntityRec {
        entity_id: entity_id.into(),
        name,
        domain,
        platform: platform.map(str::to_string),
        area: area.map(str::to_string),
        aliases,
        tags: vec![],
    }
}

fn build_states(entities: &[EntityRec]) -> HashMap<String, EntityState> {
    let mut out = HashMap::new();
    for entity in entities {
        let mut attrs = HashMap::new();
        let state = match entity.domain.as_str() {
            "light" => {
                attrs.insert("brightness".into(), serde_json::json!(204));
                "on"
            }
            "cover" => {
                attrs.insert("current_position".into(), serde_json::json!(100));
                "open"
            }
            "climate" => {
                attrs.insert("temperature".into(), serde_json::json!(21));
                attrs.insert("current_temperature".into(), serde_json::json!(20.5));
                "heat"
            }
            "fan" => {
                attrs.insert("percentage".into(), serde_json::json!(50));
                "on"
            }
            "lock" => "locked",
            "media_player" => {
                attrs.insert("volume_level".into(), serde_json::json!(0.4));
                attrs.insert("media_title".into(), serde_json::json!("Bohemian Rhapsody"));
                attrs.insert("media_artist".into(), serde_json::json!("Queen"));
                "playing"
            }
            "vacuum" => "docked",
            "binary_sensor" => "off",
            "sensor" => {
                if entity.entity_id.contains("humidity") {
                    attrs.insert("unit_of_measurement".into(), serde_json::json!("%"));
                    "48"
                } else {
                    attrs.insert("unit_of_measurement".into(), serde_json::json!("°C"));
                    "21.5"
                }
            }
            "weather" => {
                attrs.insert("temperature".into(), serde_json::json!(18));
                attrs.insert("temperature_unit".into(), serde_json::json!("°C"));
                "partlycloudy"
            }
            _ => "off",
        };
        out.insert(entity.entity_id.clone(), EntityState { state: state.into(), attributes: attrs });
    }
    out
}
