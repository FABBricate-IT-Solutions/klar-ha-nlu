//! Home Assistant AI Task decision / evaluation endpoint (`POST /api/v2/llm/evaluate`).
//! Evaluates typed `noul` (yes-probability), `choice` (named alternatives), and `score` (ordered levels)
//! questions against supplied state using Klar's configured LLM with strict probability normalization.

use crate::io::auth::writes_allowed;
use crate::io::llm_calls::record_llm;
use crate::io::state::AppState;
use crate::llm::{chat_turn, ChatMessage, ChatRequest};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Instant;

#[derive(Debug, Deserialize)]
pub struct EvalQuestionIn {
    #[serde(rename = "type")]
    pub kind: String, // "noul" | "choice" | "score"
    pub instructions: String,
    #[serde(default)]
    pub criteria: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct EvaluateIn {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub state: Value,
    pub questions: BTreeMap<String, EvalQuestionIn>,
}

#[derive(Debug, Serialize)]
pub struct EvaluateOut {
    pub answers: BTreeMap<String, Value>,
}

pub async fn llm_evaluate(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<EvaluateIn>,
) -> Result<Json<EvaluateOut>, StatusCode> {
    if !writes_allowed(Some(peer), &headers, &state.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if body.questions.is_empty() || body.questions.len() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let endpoint = state.llm.lock().await.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let system = "You are a deterministic Home Assistant decision evaluator. Judge every question against the provided state and return ONLY one valid JSON object mapping each question ID to its normalized probability result. No markdown fences, no prose.\n\
Schema per question type:\n\
- type=\"noul\": {\"noul\": <float 0.0..1.0 probability of yes>}\n\
- type=\"choice\": {\"probabilities\": {<each criterion key>: <float >=0 summing to 1.0>}}\n\
- type=\"score\": {\"probabilities\": [<float >=0 for each ordered level summing to 1.0>]}";

    let user_payload = json!({
        "task_name": body.name,
        "state": body.state,
        "questions": body.questions.iter().map(|(id, q)| (id.clone(), json!({
            "type": q.kind,
            "instructions": q.instructions,
            "criteria": q.criteria,
        }))).collect::<BTreeMap<_, _>>(),
    });
    let req = ChatRequest {
        messages: vec![
            ChatMessage::new("system", system),
            ChatMessage::new("user", serde_json::to_string(&user_payload).unwrap_or_default()),
        ],
        stream: Some(false),
        max_tokens: Some(768),
        temperature: Some(0.0),
        tools: None,
        tool_choice: None,
        kv_slot: Some("bench:eval".into()),
    };

    let started = Instant::now();
    let model = endpoint.model.clone();
    let turn = match chat_turn(&endpoint, req).await {
        Ok(t) => {
            record_llm(&state.llm_calls, "evaluate", started, &model, true, None, t.usage.as_ref());
            t
        }
        Err(_) => {
            record_llm(&state.llm_calls, "evaluate", started, &model, false, None, None);
            return Err(StatusCode::BAD_GATEWAY);
        }
    };

    let parsed = extract_json_object(&turn.text).unwrap_or_else(|| json!({}));
    let answers = normalize_evaluation_answers(&body.questions, &parsed);
    Ok(Json(EvaluateOut { answers }))
}

fn extract_json_object(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map(|s| s.trim_end_matches("```").trim())
        .unwrap_or(trimmed);
    let lo = stripped.find('{')?;
    let hi = stripped.rfind('}')?;
    serde_json::from_str(&stripped[lo..=hi]).ok()
}

pub(crate) fn normalize_evaluation_answers(questions: &BTreeMap<String, EvalQuestionIn>, raw: &Value) -> BTreeMap<String, Value> {
    let root = raw.get("answers").and_then(|v| v.as_object()).or_else(|| raw.as_object());
    let mut out = BTreeMap::new();
    for (qid, q) in questions {
        let entry = root.and_then(|m| m.get(qid));
        let answer = match q.kind.trim().to_ascii_lowercase().as_str() {
            "noul" => {
                let p = entry.and_then(|v| v.get("noul").and_then(Value::as_f64).or_else(|| v.as_f64())).unwrap_or(0.5).clamp(0.0, 1.0);
                json!({ "type": "noul", "noul": round4(p) })
            }
            "choice" => {
                let keys: Vec<String> =
                    q.criteria.as_ref().and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default();
                let mut probs = BTreeMap::new();
                let raw_probs = entry.and_then(|v| v.get("probabilities").and_then(Value::as_object));
                let chosen_hint = entry.and_then(|v| v.get("choice").and_then(Value::as_str));
                let mut sum = 0.0_f64;
                for k in &keys {
                    let v = raw_probs.and_then(|m| m.get(k)).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).unwrap_or(0.0);
                    probs.insert(k.clone(), v);
                    sum += v;
                }
                if sum <= 0.0 && !keys.is_empty() {
                    if let Some(hint) = chosen_hint.filter(|h| keys.iter().any(|k| k == h)) {
                        for k in &keys {
                            probs.insert(k.clone(), if k == hint { 0.85 } else { 0.15 / (keys.len().saturating_sub(1).max(1) as f64) });
                        }
                    } else {
                        let uni = 1.0 / keys.len() as f64;
                        for k in &keys {
                            probs.insert(k.clone(), uni);
                        }
                    }
                    sum = probs.values().sum();
                }
                let mut best_key = keys.first().cloned().unwrap_or_default();
                let mut best_p = -1.0_f64;
                let mut norm_probs = serde_json::Map::new();
                for k in &keys {
                    let p = if sum > 0.0 { probs.get(k).copied().unwrap_or(0.0) / sum } else { 0.0 };
                    if p > best_p {
                        best_p = p;
                        best_key = k.clone();
                    }
                    norm_probs.insert(k.clone(), json!(round4(p)));
                }
                json!({ "type": "choice", "choice": best_key, "probabilities": Value::Object(norm_probs) })
            }
            "score" => {
                let n = q.criteria.as_ref().and_then(Value::as_array).map(Vec::len).unwrap_or(2).max(2);
                let mut vals: Vec<f64> = vec![0.0; n];
                if let Some(arr) = entry.and_then(|v| v.get("probabilities").and_then(Value::as_array)) {
                    for (i, item) in arr.iter().take(n).enumerate() {
                        if let Some(x) = item.as_f64().filter(|x| x.is_finite() && *x >= 0.0) {
                            vals[i] = x;
                        }
                    }
                }
                let mut sum: f64 = vals.iter().sum();
                if sum <= 0.0 {
                    if let Some(s) = entry.and_then(|v| v.get("score").and_then(Value::as_f64)).filter(|x| x.is_finite()) {
                        let clamped = s.clamp(0.0, (n - 1) as f64);
                        let lo = clamped.floor() as usize;
                        let hi = clamped.ceil() as usize;
                        if lo == hi {
                            vals[lo] = 1.0;
                        } else {
                            vals[hi] = clamped - lo as f64;
                            vals[lo] = 1.0 - vals[hi];
                        }
                    } else {
                        vals.fill(1.0 / n as f64);
                    }
                    sum = vals.iter().sum();
                }
                let probs: Vec<f64> = vals.into_iter().map(|v| round4(if sum > 0.0 { v / sum } else { 0.0 })).collect();
                let expected: f64 = probs.iter().enumerate().map(|(i, &p)| i as f64 * p).sum();
                json!({ "type": "score", "score": round4(expected), "probabilities": probs })
            }
            _ => json!({ "type": "noul", "noul": 0.5 }),
        };
        out.insert(qid.clone(), answer);
    }
    out
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_noul_choice_and_score_answers() {
        let mut qs = BTreeMap::new();
        qs.insert("delivered".into(), EvalQuestionIn { kind: "noul".into(), instructions: "Arrived?".into(), criteria: None });
        qs.insert(
            "location".into(),
            EvalQuestionIn {
                kind: "choice".into(),
                instructions: "Where?".into(),
                criteria: Some(json!({"door": "At door", "other": "Elsewhere"})),
            },
        );
        qs.insert(
            "urgency".into(),
            EvalQuestionIn { kind: "score".into(), instructions: "Urgent?".into(), criteria: Some(json!(["none", "soon", "now"])) },
        );
        let raw = json!({
            "delivered": { "noul": 0.95 },
            "location": { "probabilities": { "door": 9, "other": 1 } },
            "urgency": { "probabilities": [8, 2, 0] }
        });
        let ans = normalize_evaluation_answers(&qs, &raw);
        assert_eq!(ans["delivered"]["noul"], json!(0.95));
        assert_eq!(ans["location"]["choice"], json!("door"));
        assert_eq!(ans["location"]["probabilities"]["door"], json!(0.9));
        assert_eq!(ans["urgency"]["score"], json!(0.2));
    }
}
