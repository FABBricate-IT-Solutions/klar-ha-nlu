//! People, multi-device voice samples, personal Home Assistant "things" & voiceprint cache.

use crate::voice::audio::{highpass_voice, normalize_speech, read_wav, write_wav};
use crate::voice::config::{SpeakerModelKey, SAMPLE_RATE};
use crate::voice::embedder::SpeakerEmbedder;
use crate::voice::scoring::l2_normalize;
use crate::voice::vad::{extract_speech, VadModel};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const WINDOW_S: f32 = 4.0;
const HOP_S: f32 = 2.0;
const MIN_SPEECH_S: f32 = 0.8;
/// Increment when enrollment DSP preprocessing changes so cached profiles rebuild automatically on load.
const PROFILE_DSP_VERSION: u32 = 2;

pub const PALETTE: &[&str] = &["#4F8A6E", "#7B61FF", "#D98A2B", "#3B82F6", "#14B8A6", "#EC4899", "#F59E0B", "#10B981"];

fn now_unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn valid_hex_color(c: &str) -> bool {
    let s = c.trim();
    let Some(hex) = s.strip_prefix('#') else { return false };
    matches!(hex.len(), 3 | 6) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonThings {
    pub person_entity: Option<String>,
    pub calendar: Option<String>,
    pub todo_list: Option<String>,
    pub playlist: Option<String>,
}

/// Per-person Klar preferences: personality, custom prompt, preferred TTS voice, language & LED effect.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonPreferences {
    pub personality: Option<String>,
    pub extra_prompt: Option<String>,
    pub tts_voice: Option<String>,
    pub language: Option<String>,
    pub led_effect: Option<String>,
}

impl PersonPreferences {
    pub fn sanitized(mut self) -> Self {
        let clean_opt = |v: Option<String>, max_chars: usize| -> Option<String> {
            v.map(|s| s.trim().chars().take(max_chars).collect::<String>()).filter(|s| !s.is_empty())
        };
        self.personality = clean_opt(self.personality, 32);
        self.extra_prompt = clean_opt(self.extra_prompt, 1200);
        self.tts_voice = clean_opt(self.tts_voice, 80);
        self.language = clean_opt(self.language, 16);
        self.led_effect = clean_opt(self.led_effect, 24)
            .filter(|e| matches!(e.as_str(), "off" | "blink" | "double_blink" | "pulse" | "breathe" | "solid" | "rainbow"));
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSampleMeta {
    pub id: String,
    pub filename: String,
    pub source: String,
    pub speech_s: f32,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub things: PersonThings,
    #[serde(default)]
    pub prefs: PersonPreferences,
    #[serde(default)]
    pub samples: Vec<VoiceSampleMeta>,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonSummary {
    pub id: String,
    pub name: String,
    pub color: String,
    pub things: PersonThings,
    pub prefs: PersonPreferences,
    pub sample_count: usize,
    pub total_speech_s: f32,
    pub has_voice: bool,
    pub samples: Vec<VoiceSampleMeta>,
    pub created_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProfileEntry {
    centroid: Vec<f32>,
    sample_embeddings: Vec<Vec<f32>>,
    window_count: usize,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ModelProfilesFile {
    #[serde(default)]
    dsp_version: u32,
    profiles: HashMap<String, ProfileEntry>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PeopleFile {
    people: Vec<Person>,
}

pub fn window_embeddings(embedder: &dyn SpeakerEmbedder, speech: &[f32]) -> Result<Vec<Vec<f32>>, String> {
    let min_samples = (MIN_SPEECH_S * SAMPLE_RATE as f32) as usize;
    if speech.len() < min_samples {
        return Ok(Vec::new());
    }
    let win = (WINDOW_S * SAMPLE_RATE as f32) as usize;
    let hop = (HOP_S * SAMPLE_RATE as f32) as usize;
    if speech.len() <= win {
        return Ok(vec![embedder.embed(speech)?]);
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start + win <= speech.len() {
        out.push(embedder.embed(&speech[start..start + win])?);
        start += hop;
    }
    if speech.len() - (start.saturating_sub(hop) + win) >= min_samples {
        out.push(embedder.embed(&speech[speech.len() - win..])?);
    }
    Ok(out)
}

pub type VoiceprintSet = (HashMap<String, Vec<f32>>, HashMap<String, Vec<Vec<f32>>>);

pub struct PeopleStore {
    data_dir: PathBuf,
    people: RwLock<HashMap<String, Person>>,
    profiles: RwLock<HashMap<SpeakerModelKey, HashMap<String, ProfileEntry>>>,
}

impl PeopleStore {
    pub fn load(voice_dir: &Path) -> Self {
        let _ = fs::create_dir_all(voice_dir.join("voices"));
        let _ = fs::create_dir_all(voice_dir.join("profiles"));

        let mut people_map = HashMap::new();
        if let Ok(txt) = fs::read_to_string(voice_dir.join("people.json")) {
            if let Ok(parsed) = serde_json::from_str::<PeopleFile>(&txt) {
                for p in parsed.people {
                    people_map.insert(p.id.clone(), p);
                }
            }
        }

        let mut profiles_map = HashMap::new();
        for key in [SpeakerModelKey::Accurate, SpeakerModelKey::Light] {
            let path = voice_dir.join("profiles").join(format!("{}.json", key.as_str()));
            if let Ok(txt) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<ModelProfilesFile>(&txt) {
                    if parsed.dsp_version == PROFILE_DSP_VERSION {
                        profiles_map.insert(key, parsed.profiles);
                    }
                }
            }
        }

        Self { data_dir: voice_dir.to_path_buf(), people: RwLock::new(people_map), profiles: RwLock::new(profiles_map) }
    }

    pub fn list(&self) -> Vec<PersonSummary> {
        let guard = self.people.read();
        let mut items: Vec<Person> = guard.values().cloned().collect();
        items.sort_by(|a, b| a.created_at.total_cmp(&b.created_at));
        items.into_iter().map(|p| self.to_summary(p)).collect()
    }

    pub fn get(&self, person_id: &str) -> Option<Person> {
        self.people.read().get(person_id).cloned()
    }

    pub fn get_summary(&self, person_id: &str) -> Option<PersonSummary> {
        self.get(person_id).map(|p| self.to_summary(p))
    }

    fn to_summary(&self, p: Person) -> PersonSummary {
        let total_speech_s: f32 = p.samples.iter().map(|s| s.speech_s).sum();
        PersonSummary {
            sample_count: p.samples.len(),
            total_speech_s: (total_speech_s * 10.0).round() / 10.0,
            has_voice: !p.samples.is_empty(),
            id: p.id,
            name: p.name,
            color: p.color,
            things: p.things,
            prefs: p.prefs,
            samples: p.samples,
            created_at: p.created_at,
        }
    }

    pub fn add(&self, name: &str, color: Option<String>, things: Option<PersonThings>) -> Result<PersonSummary, String> {
        self.add_with_prefs(name, color, things, None)
    }

    pub fn add_with_prefs(
        &self,
        name: &str,
        color: Option<String>,
        things: Option<PersonThings>,
        prefs: Option<PersonPreferences>,
    ) -> Result<PersonSummary, String> {
        let clean = name.trim();
        if clean.is_empty() || clean.chars().count() > 48 {
            return Err("name must be 1 to 48 characters".to_string());
        }
        let mut guard = self.people.write();
        if guard.values().any(|p| p.name.eq_ignore_ascii_case(clean)) {
            return Err(format!("'{clean}' already exists"));
        }
        let used: HashSet<&str> = guard.values().map(|p| p.color.as_str()).collect();
        let chosen_color = color.map(|c| c.trim().to_string()).filter(|c| valid_hex_color(c)).unwrap_or_else(|| {
            PALETTE.iter().copied().find(|c| !used.contains(c)).unwrap_or(PALETTE[guard.len() % PALETTE.len()]).to_string()
        });
        let person = Person {
            id: Uuid::new_v4().simple().to_string()[..12].to_string(),
            name: clean.to_string(),
            color: chosen_color,
            things: things.unwrap_or_default(),
            prefs: prefs.unwrap_or_default().sanitized(),
            samples: Vec::new(),
            created_at: now_unix(),
        };
        guard.insert(person.id.clone(), person.clone());
        self.save_people_locked(&guard)?;
        drop(guard);
        Ok(self.to_summary(person))
    }

    pub fn update(
        &self,
        person_id: &str,
        name: Option<String>,
        color: Option<String>,
        things: Option<PersonThings>,
    ) -> Result<PersonSummary, String> {
        self.update_with_prefs(person_id, name, color, things, None)
    }

    pub fn update_with_prefs(
        &self,
        person_id: &str,
        name: Option<String>,
        color: Option<String>,
        things: Option<PersonThings>,
        prefs: Option<PersonPreferences>,
    ) -> Result<PersonSummary, String> {
        let mut guard = self.people.write();
        if let Some(ref new_name) = name {
            let trimmed = new_name.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 48 {
                return Err("name must be 1 to 48 characters".to_string());
            }
            if guard.values().any(|p| p.id != person_id && p.name.eq_ignore_ascii_case(trimmed)) {
                return Err(format!("'{trimmed}' already exists"));
            }
        }
        let person = guard.get_mut(person_id).ok_or_else(|| format!("person '{person_id}' not found"))?;
        if let Some(n) = name {
            person.name = n.trim().to_string();
        }
        if let Some(c) = color {
            let trimmed = c.trim();
            if valid_hex_color(trimmed) {
                person.color = trimmed.to_string();
            }
        }
        if let Some(t) = things {
            person.things = t;
        }
        if let Some(pr) = prefs {
            person.prefs = pr.sanitized();
        }
        let cloned = person.clone();
        self.save_people_locked(&guard)?;
        drop(guard);
        Ok(self.to_summary(cloned))
    }

    pub fn delete(&self, person_id: &str) -> Result<(), String> {
        let mut guard = self.people.write();
        if guard.remove(person_id).is_none() {
            return Err(format!("person '{person_id}' not found"));
        }
        self.save_people_locked(&guard)?;
        drop(guard);

        let dir = self.person_voice_dir(person_id);
        if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
        let mut prof = self.profiles.write();
        for (key, map) in prof.iter_mut() {
            if map.remove(person_id).is_some() {
                let _ = self.save_profiles_for_key(*key, map);
            }
        }
        Ok(())
    }

    pub fn add_voice_sample(
        &self,
        person_id: &str,
        audio: &[f32],
        source: &str,
        vad: &dyn VadModel,
        embedder: &dyn SpeakerEmbedder,
        already_speech_only: bool,
    ) -> Result<VoiceSampleMeta, String> {
        if self.get(person_id).is_none() {
            return Err(format!("person '{person_id}' not found"));
        }
        let filtered = highpass_voice(audio);
        let pre_leveled = normalize_speech(&filtered, -18.0, 0.85, 34.0);
        let speech = if already_speech_only {
            pre_leveled
        } else {
            let extracted = extract_speech(vad, &pre_leveled);
            normalize_speech(&extracted, -18.0, 0.85, 30.0)
        };
        let speech_s = speech.len() as f32 / SAMPLE_RATE as f32;
        if speech_s < MIN_SPEECH_S {
            return Err(format!("recording has only {speech_s:.2}s of speech (need at least {MIN_SPEECH_S:.1}s)"));
        }

        let sample_id = Uuid::new_v4().simple().to_string()[..12].to_string();
        let filename = format!("{sample_id}.wav");
        write_wav(&self.person_voice_dir(person_id).join(&filename), &speech)?;

        let meta = VoiceSampleMeta {
            id: sample_id,
            filename,
            source: source.to_string(),
            speech_s: (speech_s * 100.0).round() / 100.0,
            created_at: now_unix(),
        };

        {
            let mut guard = self.people.write();
            let person = guard.get_mut(person_id).ok_or_else(|| format!("person '{person_id}' not found"))?;
            person.samples.push(meta.clone());
            self.save_people_locked(&guard)?;
        }

        self.rebuild_person_profile(person_id, embedder)?;
        Ok(meta)
    }

    pub fn delete_voice_sample(&self, person_id: &str, sample_id: &str, embedder: &dyn SpeakerEmbedder) -> Result<(), String> {
        let filename = {
            let mut guard = self.people.write();
            let person = guard.get_mut(person_id).ok_or_else(|| format!("person '{person_id}' not found"))?;
            let pos = person.samples.iter().position(|s| s.id == sample_id).ok_or_else(|| format!("sample '{sample_id}' not found"))?;
            let removed = person.samples.remove(pos);
            self.save_people_locked(&guard)?;
            removed.filename
        };
        let _ = fs::remove_file(self.person_voice_dir(person_id).join(filename));
        self.rebuild_person_profile(person_id, embedder)?;
        Ok(())
    }

    pub fn sample_wav_path(&self, person_id: &str, sample_id: &str) -> Option<PathBuf> {
        let person = self.get(person_id)?;
        let sample = person.samples.iter().find(|s| s.id == sample_id)?;
        let path = self.person_voice_dir(person_id).join(&sample.filename);
        path.is_file().then_some(path)
    }

    pub fn combined_voice_audio(&self, person_id: &str) -> Result<Vec<f32>, String> {
        let person = self.get(person_id).ok_or_else(|| format!("person '{person_id}' not found"))?;
        let max_samples = 30 * SAMPLE_RATE as usize;
        let mut combined = Vec::new();
        for s in &person.samples {
            if let Ok(wav) = read_wav(&self.person_voice_dir(person_id).join(&s.filename)) {
                let cleaned = highpass_voice(&wav);
                let take = cleaned.len().min(max_samples.saturating_sub(combined.len()));
                combined.extend_from_slice(&cleaned[..take]);
                if combined.len() >= max_samples {
                    break;
                }
            }
        }
        if combined.is_empty() {
            return Err(format!("person '{person_id}' has no voice audio on disk"));
        }
        Ok(normalize_speech(&combined, -18.0, 0.85, 34.0))
    }

    pub fn rebuild_person_profile(&self, person_id: &str, embedder: &dyn SpeakerEmbedder) -> Result<(), String> {
        let key = embedder.spec().key;
        let Some(person) = self.get(person_id) else {
            return Ok(());
        };
        let mut all_windows: Vec<Vec<f32>> = Vec::new();
        let mut sample_centroids: Vec<Vec<f32>> = Vec::new();

        for s in &person.samples {
            let path = self.person_voice_dir(person_id).join(&s.filename);
            if !path.is_file() {
                continue;
            }
            if let Ok(wav) = read_wav(&path) {
                let cleaned = highpass_voice(&wav);
                let leveled = normalize_speech(&cleaned, -18.0, 0.85, 34.0);
                if let Ok(wins) = window_embeddings(embedder, &leveled) {
                    if !wins.is_empty() {
                        let mut sum = vec![0.0_f32; wins[0].len()];
                        for w in &wins {
                            for (a, &b) in sum.iter_mut().zip(w.iter()) {
                                *a += b;
                            }
                            all_windows.push(w.clone());
                        }
                        sample_centroids.push(l2_normalize(&sum));
                    }
                }
            }
        }

        let mut prof = self.profiles.write();
        // Invalidate cached voiceprints for other model keys so switching models rebuilds from current samples.
        for (&other_key, other_map) in prof.iter_mut() {
            if other_key != key && other_map.remove(person_id).is_some() {
                let _ = self.save_profiles_for_key(other_key, other_map);
            }
        }
        let map = prof.entry(key).or_default();
        if all_windows.is_empty() {
            map.remove(person_id);
        } else {
            let mut sum = vec![0.0_f32; all_windows[0].len()];
            for w in &all_windows {
                for (a, &b) in sum.iter_mut().zip(w.iter()) {
                    *a += b;
                }
            }
            map.insert(
                person_id.to_string(),
                ProfileEntry { centroid: l2_normalize(&sum), sample_embeddings: sample_centroids, window_count: all_windows.len() },
            );
        }
        self.save_profiles_for_key(key, map)
    }

    pub fn profiles_ready(&self, key: SpeakerModelKey) -> bool {
        let people = self.people.read();
        let prof = self.profiles.read();
        let existing = prof.get(&key);
        people.values().filter(|p| !p.samples.is_empty()).all(|p| existing.is_some_and(|m| m.contains_key(&p.id)))
    }

    pub fn ensure_profiles(&self, embedder: &dyn SpeakerEmbedder) -> Result<usize, String> {
        let key = embedder.spec().key;
        let ids: Vec<String> = {
            let people = self.people.read();
            let prof = self.profiles.read();
            let existing = prof.get(&key);
            people
                .values()
                .filter(|p| !p.samples.is_empty())
                .filter(|p| existing.map(|m| !m.contains_key(&p.id)).unwrap_or(true))
                .map(|p| p.id.clone())
                .collect()
        };
        let count = ids.len();
        for id in ids {
            self.rebuild_person_profile(&id, embedder)?;
        }
        Ok(count)
    }

    pub fn voiceprints(&self, model_key: SpeakerModelKey) -> VoiceprintSet {
        let prof = self.profiles.read();
        let mut centroids = HashMap::new();
        let mut banks = HashMap::new();
        if let Some(map) = prof.get(&model_key) {
            for (pid, entry) in map {
                centroids.insert(pid.clone(), entry.centroid.clone());
                if !entry.sample_embeddings.is_empty() {
                    banks.insert(pid.clone(), entry.sample_embeddings.clone());
                }
            }
        }
        (centroids, banks)
    }

    pub fn sync_ha_persons(&self, ha_persons: &[(String, String)]) -> usize {
        let mut added = 0;
        for (entity_id, friendly_name) in ha_persons {
            let exists = self
                .people
                .read()
                .values()
                .any(|p| p.things.person_entity.as_deref() == Some(entity_id.as_str()) || p.name.eq_ignore_ascii_case(friendly_name));
            if !exists {
                let things = PersonThings { person_entity: Some(entity_id.clone()), ..PersonThings::default() };
                if self.add(friendly_name, None, Some(things)).is_ok() {
                    added += 1;
                }
            } else {
                let mut guard = self.people.write();
                if let Some(p) = guard.values_mut().find(|p| p.things.person_entity.is_none() && p.name.eq_ignore_ascii_case(friendly_name))
                {
                    p.things.person_entity = Some(entity_id.clone());
                    let _ = self.save_people_locked(&guard);
                }
            }
        }
        added
    }

    fn person_voice_dir(&self, person_id: &str) -> PathBuf {
        self.data_dir.join("voices").join(person_id).join("enroll")
    }

    fn save_people_locked(&self, map: &HashMap<String, Person>) -> Result<(), String> {
        let mut list: Vec<Person> = map.values().cloned().collect();
        list.sort_by(|a, b| a.created_at.total_cmp(&b.created_at));
        let path = self.data_dir.join("people.json");
        let tmp = path.with_extension("json.part");
        let json = serde_json::to_string_pretty(&PeopleFile { people: list }).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    fn save_profiles_for_key(&self, key: SpeakerModelKey, map: &HashMap<String, ProfileEntry>) -> Result<(), String> {
        let dir = self.data_dir.join("profiles");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{}.json", key.as_str()));
        let tmp = path.with_extension("json.part");
        let json = serde_json::to_string(&ModelProfilesFile { dsp_version: PROFILE_DSP_VERSION, profiles: map.clone() })
            .map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }
}
