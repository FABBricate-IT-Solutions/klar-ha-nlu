use klar_nlu::lang::pin_language;
use klar_nlu::nlu::parse;
use klar_nlu::session::Session;
use klar_nlu::types::{AreaRec, EntityRec, HomeGraph, ParseDecision, Settings};

fn home() -> HomeGraph {
    HomeGraph {
        areas: vec![
            AreaRec { id: "living".into(), name: "Phòng khách".into(), aliases: vec![], floor_id: None },
            AreaRec { id: "kitchen".into(), name: "Nhà bếp".into(), aliases: vec![], floor_id: None },
        ],
        floors: vec![],
        entities: vec![
            EntityRec { entity_id: "sensor.living_temp".into(), name: "Nhiệt độ phòng khách".into(), domain: "sensor".into(), area: Some("living".into()), aliases: vec![], state: Some("21".into()), device_class: Some("temperature".into()), ..Default::default() },
            EntityRec { entity_id: "climate.living".into(), name: "Máy sưởi".into(), domain: "climate".into(), area: Some("living".into()), aliases: vec![], state: Some("heat".into()), device_class: None, ..Default::default() },
            EntityRec { entity_id: "light.living".into(), name: "Đèn phòng khách".into(), domain: "light".into(), area: Some("living".into()), aliases: vec![], state: Some("on".into()), device_class: None, ..Default::default() },
        ],
    }
}

#[test]
fn t() {
    pin_language("vi");
    let settings = Settings { languages: vec!["vi".into()], ..Settings::default() };
    let o = parse("Nhiệt độ phòng khách là bao nhiêu?", &home(), &mut Session::default(), &[], &settings);
    eprintln!("DEC {:?} speech={:?}", o.decision, o.speech);
    eprintln!("PLAN {:?}", o.plan.as_ref().map(|p| p.intents().into_iter().map(|i| format!("{} {:?}", i.name, i.slots.iter().map(|s| format!("{}={}", s.name,s.value)).collect::<Vec<_>>())).collect::<Vec<_>>()));
}
