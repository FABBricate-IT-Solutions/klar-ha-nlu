use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityRec {
    pub entity_id: String,
    pub name: String,
    pub domain: String,
    #[serde(default)]
    pub platform: Option<String>,
    pub area: Option<String>,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorRec {
    pub floor_id: String,
    pub name: String,
    pub aliases: Vec<String>,
    #[serde(default)]
    pub level: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AreaRec {
    pub area_id: String,
    pub name: String,
    pub aliases: Vec<String>,
    #[serde(default)]
    pub floor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HomePolicy {
    #[serde(default)]
    pub infra_id: Vec<String>,
    #[serde(default)]
    pub infra_name: Vec<String>,
    #[serde(default)]
    pub timer_hints: HashMap<i32, String>,
    #[serde(default)]
    pub preferred_climate: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct EntityState {
    pub state: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attributes: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HomeGraph {
    pub entities: Vec<EntityRec>,
    pub areas: Vec<AreaRec>,
    #[serde(default)]
    pub floors: Vec<FloorRec>,
    #[serde(default)]
    pub scene_members: HashMap<String, Vec<String>>,
    /// `None` means no Assist expose list is available. `Some` limits the visible IDs.
    #[serde(default)]
    pub assist: Option<HashSet<String>>,
    #[serde(default)]
    pub policy: HomePolicy,
    /// Extra HA-registered intent names (intent_script). Compiled plans stay on KNOWN_INTENTS.
    #[serde(default)]
    pub registered_intents: Vec<String>,
    /// Home Assistant's device class per entity id ("garage", "gate", "door", "blind"),
    /// where the registry knows one. A cover's class says whether it is a way into the home.
    #[serde(default)]
    pub device_classes: HashMap<String, String>,
    /// Optional compact live state + key attributes pushed by Home Assistant sync.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub states: HashMap<String, EntityState>,
    /// Folded names built at load. `None` means callers fold on the fly.
    #[serde(skip)]
    pub label_index: Option<LabelIndex>,
}

#[derive(Debug, Clone)]
pub struct StoredLabel {
    pub raw: String,
    pub folded: String,
    pub tag: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LabelIndex {
    pub tokens: HashSet<String>,
    pub entities: HashMap<String, Vec<StoredLabel>>,
    /// Entity indices that mention a folded label token. Built at load (R-09).
    pub by_token: HashMap<String, Vec<usize>>,
}

impl HomeGraph {
    pub fn areas_on_floor<'a>(&'a self, floor_id: &'a str) -> impl Iterator<Item = &'a AreaRec> + 'a {
        self.areas.iter().filter(move |area| area.floor_id.as_deref() == Some(floor_id))
    }

    pub fn floor(&self, floor_id: &str) -> Option<&FloorRec> {
        self.floors.iter().find(|floor| floor.floor_id == floor_id)
    }

    pub fn device_class(&self, entity_id: &str) -> Option<&str> {
        self.device_classes.get(entity_id).map(String::as_str)
    }

    pub fn entity_state(&self, entity_id: &str) -> Option<&EntityState> {
        self.states.get(entity_id)
    }

    pub fn allows_intent(&self, name: &str) -> bool {
        crate::types::known_intent(name) || self.registered_intents.iter().any(|item| item == name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomSentence {
    pub phrase: String,
    pub intent: String,
    pub slots: HashMap<String, String>,
}
