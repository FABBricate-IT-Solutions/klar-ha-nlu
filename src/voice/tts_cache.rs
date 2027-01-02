//! Configurable in-memory LRU reply cache for synthesized TTS PCM audio
//! with bounded entry count, RAM byte budget, and optional TTL expiry.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

pub const DEFAULT_LRU_CACHE_ENTRIES: usize = 128;
pub const DEFAULT_LRU_CACHE_MB: usize = 32;

pub struct CachedPcm {
    pub pcm16: Vec<u8>,
    pub sample_rate: u32,
    pub engine: String,
    pub model: String,
    pub inserted_at: Instant,
}

pub struct TtsLruCache {
    map: HashMap<String, CachedPcm>,
    order: VecDeque<String>,
    max_entries: usize,
    max_bytes: usize,
    ttl_s: u64,
    pub total_bytes: usize,
}

impl Default for TtsLruCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TtsLruCache {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            max_entries: DEFAULT_LRU_CACHE_ENTRIES,
            max_bytes: DEFAULT_LRU_CACHE_MB * 1024 * 1024,
            ttl_s: 0,
            total_bytes: 0,
        }
    }

    pub fn configure(&mut self, max_entries: usize, max_mb: usize, ttl_s: u64) {
        self.max_entries = max_entries.clamp(16, 2048);
        self.max_bytes = max_mb.clamp(4, 512) * 1024 * 1024;
        self.ttl_s = ttl_s;
        self.prune_expired();
        self.evict_overflow();
    }

    fn prune_expired(&mut self) {
        if self.ttl_s == 0 {
            return;
        }
        let ttl = Duration::from_secs(self.ttl_s);
        let now = Instant::now();
        let mut keep = VecDeque::with_capacity(self.order.len());
        while let Some(key) = self.order.pop_front() {
            let expired = self.map.get(&key).is_some_and(|e| now.duration_since(e.inserted_at) >= ttl);
            if expired {
                if let Some(removed) = self.map.remove(&key) {
                    self.total_bytes = self.total_bytes.saturating_sub(removed.pcm16.len());
                }
            } else {
                keep.push_back(key);
            }
        }
        self.order = keep;
    }

    fn evict_overflow(&mut self) {
        while self.map.len() > self.max_entries || self.total_bytes > self.max_bytes {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.map.remove(&old) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.pcm16.len());
            }
        }
    }

    pub fn get(&mut self, key: &str) -> Option<(Vec<u8>, u32, String, String)> {
        if self.ttl_s > 0 {
            let expired = self.map.get(key).is_some_and(|e| e.inserted_at.elapsed() >= Duration::from_secs(self.ttl_s));
            if expired {
                if let Some(removed) = self.map.remove(key) {
                    self.total_bytes = self.total_bytes.saturating_sub(removed.pcm16.len());
                }
                if let Some(pos) = self.order.iter().position(|k| k == key) {
                    self.order.remove(pos);
                }
                return None;
            }
        }
        let entry = self.map.get(key)?;
        let out = (entry.pcm16.clone(), entry.sample_rate, entry.engine.clone(), entry.model.clone());
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
        Some(out)
    }

    pub fn insert(&mut self, key: String, val: CachedPcm) {
        if val.pcm16.len() > self.max_bytes {
            return;
        }
        if let Some(prev) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.pcm16.len());
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
        }
        self.prune_expired();
        self.total_bytes = self.total_bytes.saturating_add(val.pcm16.len());
        self.order.push_back(key.clone());
        self.map.insert(key, val);
        self.evict_overflow();
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.total_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(size: usize) -> CachedPcm {
        CachedPcm {
            pcm16: vec![1u8; size],
            sample_rate: 24_000,
            engine: "piper".into(),
            model: "piper-de-thorsten".into(),
            inserted_at: Instant::now(),
        }
    }

    #[test]
    fn enforces_max_entries_and_ram_budget_on_reconfigure() {
        let mut cache = TtsLruCache::new();
        cache.configure(16, 4, 0);
        for i in 0..24 {
            cache.insert(format!("k{i}"), mk(1024));
        }
        assert_eq!(cache.len(), 16);
        assert!(cache.get("k0").is_none());
        assert!(cache.get("k23").is_some());

        // RAM budget: 4 MB limit evicts older 1 MB entries.
        cache.clear();
        for i in 0..6 {
            cache.insert(format!("big{i}"), mk(1024 * 1024));
        }
        assert_eq!(cache.len(), 4);
        assert_eq!(cache.total_bytes, 4 * 1024 * 1024);
    }
}
