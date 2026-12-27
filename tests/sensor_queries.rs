//! P-17 / #329: window questions with extra words stay on window sensors, never a cover.
//! Table-driven sensor asks also cover door, motion, smoke, humidity, temperature, battery.

use klar_nlu::nlu::parse;
use klar_nlu::session::Session;
use klar_nlu::speech::render_snapshot;
use klar_nlu::types::{AreaRec, EntityRec, HomeGraph, ParseDecision, Settings, SpeechSnapshot};

fn entity(id: &str, name: &str, area: Option<&str>) -> EntityRec {
    EntityRec {
        entity_id: id.into(),
        name: name.into(),
        domain: id.split_once('.').map(|(domain, _)| domain).unwrap_or("").into(),
        platform: None,
        area: area.map(Into::into),
        aliases: vec![],
        tags: vec![],
    }
}

fn area(id: &str, name: &str) -> AreaRec {
    AreaRec { area_id: id.into(), name: name.into(), aliases: vec![], floor_id: None }
}

/// Home shaped like the #329 probe: garage cover plus window contacts (by device_class).
fn p17_home() -> HomeGraph {
    HomeGraph {
        areas: vec![area("garage", "Garage"), area("living_room", "Living Room"), area("bedroom", "Bedroom"), area("kitchen", "Kitchen")],
        entities: vec![
            entity("cover.garage_door", "Garage Door", Some("garage")),
            entity("binary_sensor.living_room_contact", "Living Room Contact", Some("living_room")),
            entity("binary_sensor.bedroom_window", "Bedroom Window", Some("bedroom")),
            entity("binary_sensor.kitchen_sensor", "Kitchen Sensor", Some("kitchen")),
            entity("light.living_room", "Living Room Light", Some("living_room")),
            entity("light.bedroom", "Bedroom Light", Some("bedroom")),
        ],
        device_classes: [
            ("cover.garage_door".into(), "garage".into()),
            ("binary_sensor.living_room_contact".into(), "window".into()),
            ("binary_sensor.bedroom_window".into(), "window".into()),
            ("binary_sensor.kitchen_sensor".into(), "window".into()),
        ]
        .into_iter()
        .collect(),
        ..HomeGraph::default()
    }
}

fn sensor_home() -> HomeGraph {
    HomeGraph {
        areas: vec![area("kitchen", "Kitchen"), area("hall", "Hall")],
        entities: vec![
            entity("cover.garage_door", "Garage Door", None),
            entity("binary_sensor.kitchen_door", "Kitchen Door", Some("kitchen")),
            entity("binary_sensor.hall_motion", "Hall Motion", Some("hall")),
            entity("binary_sensor.kitchen_smoke", "Kitchen Smoke", Some("kitchen")),
            entity("sensor.kitchen_humidity", "Kitchen Humidity", Some("kitchen")),
            entity("sensor.kitchen_temperature", "Kitchen Temperature", Some("kitchen")),
            entity("sensor.door_battery", "Door Battery", Some("hall")),
        ],
        device_classes: [
            ("cover.garage_door".into(), "garage".into()),
            ("binary_sensor.kitchen_door".into(), "door".into()),
            ("binary_sensor.hall_motion".into(), "motion".into()),
            ("binary_sensor.kitchen_smoke".into(), "smoke".into()),
            ("sensor.kitchen_humidity".into(), "humidity".into()),
            ("sensor.kitchen_temperature".into(), "temperature".into()),
            ("sensor.door_battery".into(), "battery".into()),
        ]
        .into_iter()
        .collect(),
        ..HomeGraph::default()
    }
}

fn assert_window_list(text: &str, home: &HomeGraph) {
    let out = parse(text, home, &mut Session::new(), &[], &Settings::pinned("en"));
    assert_eq!(out.decision, ParseDecision::Execute, "{text}: {out:?}");
    let intents = out.plan.as_ref().map(|plan| plan.intents()).unwrap_or_default();
    assert_eq!(intents.len(), 1, "{text}: {out:?}");
    let intent = &intents[0];
    assert_eq!(intent.name, "HassGetState", "{text}");
    assert_eq!(intent.slot("domain"), Some("binary_sensor"), "{text}");
    assert_eq!(intent.slot("device_class"), Some("window"), "{text}");
    assert_eq!(intent.slot("response"), Some("list"), "{text}");
    assert!(intent.slot("entity_id").is_none(), "{text}: named a device {intent:?}");
    assert!(intents.iter().all(|step| !step.slot("entity_id").is_some_and(|id| id.starts_with("cover."))), "{text}: named a cover {out:?}");
}

/// The ten window formulations from the #329 finding (extra words that used to hit the garage).
#[test]
fn p17_ten_window_formulations_never_name_a_cover() {
    let home = p17_home();
    for text in [
        "are any windows still open",
        "are any windows open in the house",
        "are any windows open at home",
        "did I leave any windows open",
        "did I leave a window open",
        "are any windows left open",
        "are all windows shut",
        "how many windows are open",
        "is there a window open somewhere",
        "have I left the windows open",
    ] {
        assert_window_list(text, &home);
    }
}

#[test]
fn sensor_asks_use_device_class_not_covers() {
    let home = sensor_home();
    let settings = Settings::pinned("en");
    for (text, class, domain) in [
        ("are any doors open", "door", "binary_sensor"),
        ("is there motion in the hall", "motion", "binary_sensor"),
        ("is there smoke in the kitchen", "smoke", "binary_sensor"),
        ("what is the humidity in the kitchen", "humidity", "sensor"),
        ("what is the temperature sensor in the kitchen", "temperature", "sensor"),
        ("what is the battery level", "battery", "sensor"),
    ] {
        let out = parse(text, &home, &mut Session::new(), &[], &settings);
        assert_eq!(out.decision, ParseDecision::Execute, "{text}: {out:?}");
        let intents = out.plan.as_ref().map(|plan| plan.intents()).unwrap_or_default();
        assert!(
            intents.iter().any(|intent| {
                intent.name == "HassGetState"
                    && intent.slot("device_class") == Some(class)
                    && intent.slot("domain") == Some(domain)
                    && intent.slot("response") == Some("list")
            }),
            "{text}: {out:?}"
        );
        assert!(intents.iter().all(|intent| intent.slot("entity_id") != Some("cover.garage_door")), "{text}: {out:?}");
    }
}

fn intent_slots(text: &str, lang: &str, home: &HomeGraph) -> (String, Vec<(String, String)>) {
    let out = parse(text, home, &mut Session::new(), &[], &Settings::pinned(lang));
    assert_eq!(out.decision, ParseDecision::Execute, "{text}: {out:?}");
    let intent = &out.plan.as_ref().expect("plan").intents()[0];
    let slots = ["entity_id", "domain", "device_class", "area"]
        .into_iter()
        .filter_map(|key| intent.slot(key).map(|value| (key.to_string(), value.to_string())))
        .collect();
    (intent.name.clone(), slots)
}

/// #482: the named Xiaomi sensor, not the pellet stove in the same room.
#[test]
fn named_temperature_sensor_beats_same_room_climate() {
    let home = HomeGraph {
        areas: vec![area("living", "Living")],
        entities: vec![
            entity("climate.pellet", "Pellet Stove", Some("living")),
            entity("sensor.xiaomi_living_temperature", "Xiaomi Living Temperature", Some("living")),
        ],
        device_classes: [("sensor.xiaomi_living_temperature".into(), "temperature".into())].into_iter().collect(),
        ..HomeGraph::default()
    };
    let (named, named_slots) = intent_slots("what's my xiaomi living temperature", "en", &home);
    assert_eq!(named, "HassGetState");
    assert!(named_slots.iter().any(|(key, value)| key == "entity_id" && value == "sensor.xiaomi_living_temperature"), "{named_slots:?}");
    assert!(named_slots.iter().all(|(_, value)| value != "climate.pellet"), "{named_slots:?}");

    let (room, room_slots) = intent_slots("what's my living temperature", "en", &home);
    assert_eq!(room, "HassGetState");
    assert!(room_slots.iter().any(|(key, value)| key == "area" && value == "living"), "{room_slots:?}");
    assert!(room_slots.iter().any(|(key, value)| key == "device_class" && value == "temperature"), "{room_slots:?}");
    assert!(room_slots.iter().all(|(_, value)| value != "climate.pellet"), "{room_slots:?}");
}

/// #438: a room with only a temperature sensor must not answer with another room's thermostat.
#[test]
fn room_without_climate_uses_its_temperature_sensor() {
    let home = HomeGraph {
        areas: vec![area("cuisine", "Cuisine"), area("kitchen", "Kitchen"), area("salon", "Salon")],
        entities: vec![
            entity("sensor.th_cuisine_temperature", "TH Cuisine", Some("cuisine")),
            entity("sensor.kitchen_temperature", "Kitchen Temperature", Some("kitchen")),
            entity("climate.vtherm_salon", "Thermostat Salon", Some("salon")),
        ],
        device_classes: [
            ("sensor.th_cuisine_temperature".into(), "temperature".into()),
            ("sensor.kitchen_temperature".into(), "temperature".into()),
        ]
        .into_iter()
        .collect(),
        ..HomeGraph::default()
    };
    let (french, french_slots) = intent_slots("quelle est la temperature dans la cuisine", "fr", &home);
    assert_eq!(french, "HassGetState");
    assert!(french_slots.iter().any(|(key, value)| key == "area" && value == "cuisine"), "{french_slots:?}");
    assert!(french_slots.iter().any(|(key, value)| key == "device_class" && value == "temperature"), "{french_slots:?}");
    assert!(french_slots.iter().all(|(_, value)| value != "climate.vtherm_salon"), "{french_slots:?}");

    let (english, english_slots) = intent_slots("what's the temperature in the kitchen", "en", &home);
    assert_eq!(english, "HassGetState");
    assert!(english_slots.iter().any(|(key, value)| key == "area" && value == "kitchen"), "{english_slots:?}");
    assert!(english_slots.iter().all(|(_, value)| value != "climate.vtherm_salon"), "{english_slots:?}");

    let (spoken_fr, spoken_slots) = intent_slots("quelle température fait-il dans la cuisine", "fr", &home);
    assert_eq!(spoken_fr, "HassGetState");
    assert!(spoken_slots.iter().any(|(key, value)| key == "area" && value == "cuisine"), "{spoken_slots:?}");
    assert!(spoken_slots.iter().any(|(key, value)| key == "device_class" && value == "temperature"), "{spoken_slots:?}");
    assert!(spoken_slots.iter().all(|(_, value)| value != "climate.vtherm_salon"), "{spoken_slots:?}");
}

/// Climate in the room wins over a temperature device_class list (full_home EN).
#[test]
fn room_temperature_prefers_climate_over_sensor_table() {
    let home = HomeGraph {
        areas: vec![area("living", "Living Room")],
        entities: vec![
            entity("climate.ground_thermostat", "living room thermostat", Some("living")),
            entity("sensor.living_temperature", "living room roomsensor", Some("living")),
        ],
        device_classes: [("sensor.living_temperature".into(), "temperature".into())].into_iter().collect(),
        ..HomeGraph::default()
    };
    let out = parse("what's the temperature in the living room", &home, &mut Session::new(), &[], &Settings::pinned("en"));
    assert_eq!(out.decision, ParseDecision::Execute, "{out:?}");
    let intents = out.plan.as_ref().map(|plan| plan.intents()).unwrap_or_default();
    assert!(
        intents.iter().any(|intent| {
            matches!(intent.name.as_str(), "HassClimateGetTemperature" | "HassGetState")
                && (intent.slot("entity_id") == Some("climate.ground_thermostat")
                    || (intent.slot("domain") == Some("climate") && intent.slot("area") == Some("living")))
        }),
        "expected climate bind, got {out:?}"
    );
    assert!(intents.iter().all(|intent| intent.slot("device_class") != Some("temperature")), "sensor table stole climate ask: {out:?}");
}

/// Named door/lock status beats a door contact list (full_home DE: tuer eingang → lock).
#[test]
fn named_door_status_prefers_lock_over_door_sensor_table() {
    let home = HomeGraph {
        areas: vec![area("entryway", "Entryway")],
        entities: vec![
            EntityRec {
                entity_id: "lock.front_door".into(),
                name: "Haustür".into(),
                domain: "lock".into(),
                platform: None,
                area: Some("entryway".into()),
                aliases: vec!["Haustür".into()],
                tags: vec!["front".into()],
            },
            entity("binary_sensor.front_door_sensor", "eingang tursensor", Some("entryway")),
        ],
        device_classes: [("binary_sensor.front_door_sensor".into(), "door".into())].into_iter().collect(),
        ..HomeGraph::default()
    };
    let settings = Settings::pinned("de");
    for text in ["status tuer eingang", "wie ist tuer eingang"] {
        let out = parse(text, &home, &mut Session::new(), &[], &settings);
        assert_eq!(out.decision, ParseDecision::Execute, "{text}: {out:?}");
        let intents = out.plan.as_ref().map(|plan| plan.intents()).unwrap_or_default();
        assert!(
            intents.iter().any(|intent| intent.name == "HassGetState" && intent.slot("entity_id") == Some("lock.front_door")),
            "{text}: expected lock.front_door, got {out:?}"
        );
        assert!(
            intents.iter().all(|intent| intent.slot("device_class") != Some("door")),
            "{text}: door sensor table stole lock status: {out:?}"
        );
    }
}

#[test]
fn empty_window_snapshot_means_no_sensors_visible() {
    let none: SpeechSnapshot = serde_json::from_value(serde_json::json!({
        "language": "en", "outcome": "success",
        "intent": {"name": "HassGetState", "slots": [
            {"name": "domain", "value": "binary_sensor"}, {"name": "device_class", "value": "window"},
            {"name": "state", "value": "on"}, {"name": "response", "value": "list"}
        ]},
        "entities": []
    }))
    .unwrap();
    assert_eq!(render_snapshot(&none).speech, "No window sensors were found.");

    let closed: SpeechSnapshot = serde_json::from_value(serde_json::json!({
        "language": "en", "outcome": "success",
        "intent": {"name": "HassGetState", "slots": [
            {"name": "domain", "value": "binary_sensor"}, {"name": "device_class", "value": "window"},
            {"name": "state", "value": "on"}, {"name": "response", "value": "list"}
        ]},
        "entities": [
            {"entity_id": "binary_sensor.kitchen_window", "name": "Kitchen Window",
             "domain": "binary_sensor", "device_class": "window", "state": "off"}
        ]
    }))
    .unwrap();
    assert_eq!(render_snapshot(&closed).speech, "No windows are open.");
}
