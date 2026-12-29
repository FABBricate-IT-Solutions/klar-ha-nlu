//! Async event broadcast hub for Klar Voice SSE streams & in-memory log ring buffer.

use parking_lot::RwLock;
use serde::Serialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

const MAX_LOGS: usize = 300;

fn now_unix() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceEvent {
    pub event: String,
    pub ts: f64,
    pub data: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceLogEntry {
    pub ts: f64,
    pub level: String,
    pub target: String,
    pub message: String,
}

pub struct VoiceEventHub {
    tx: broadcast::Sender<VoiceEvent>,
    logs: RwLock<VecDeque<VoiceLogEntry>>,
}

impl Default for VoiceEventHub {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceEventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(512);
        Self { tx, logs: RwLock::new(VecDeque::with_capacity(MAX_LOGS)) }
    }

    pub fn emit(&self, event: impl Into<String>, data: Value) {
        let ev = VoiceEvent { event: event.into(), ts: now_unix(), data };
        let _ = self.tx.send(ev);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<VoiceEvent> {
        self.tx.subscribe()
    }

    pub fn push_log(&self, level: &str, target: &str, message: impl Into<String>) {
        let entry = VoiceLogEntry { ts: now_unix(), level: level.to_string(), target: target.to_string(), message: message.into() };
        {
            let mut q = self.logs.write();
            if q.len() >= MAX_LOGS {
                q.pop_front();
            }
            q.push_back(entry.clone());
        }
        if let Ok(val) = serde_json::to_value(&entry) {
            self.emit("log", val);
        }
    }

    pub fn recent_logs(&self, limit: usize) -> Vec<VoiceLogEntry> {
        let q = self.logs.read();
        let n = limit.min(q.len());
        q.iter().skip(q.len() - n).cloned().collect()
    }
}
