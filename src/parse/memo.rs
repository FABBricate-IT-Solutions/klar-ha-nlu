//! Remembered answers of pure text functions.
//!
//! Folding a name in a script outside ASCII takes a Unicode pass per letter, and every
//! sentence folds the same device and room names. The store is shared: a sentence is read on
//! a pooled thread that is gone soon after, so a store per thread would start empty each time.

use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Entries before a store starts over. Enough for the names of a large home.
const MAX_ENTRIES: usize = 4096;
/// Longer texts are sentences, not names, and are not kept.
const MAX_KEY_BYTES: usize = 96;

pub(crate) struct Memo<V> {
    seen: LazyLock<RwLock<HashMap<String, V>>>,
}

impl<V: Clone> Memo<V> {
    pub(crate) const fn new() -> Self {
        Self { seen: LazyLock::new(RwLock::default) }
    }

    /// `read` must depend on `key` alone.
    pub(crate) fn get(&self, key: &str, read: impl FnOnce() -> V) -> V {
        if key.len() > MAX_KEY_BYTES {
            return read();
        }
        if let Some(hit) = self.seen.read().get(key) {
            return hit.clone();
        }
        let fresh = read();
        let mut seen = self.seen.write();
        if seen.len() >= MAX_ENTRIES {
            seen.clear();
        }
        seen.insert(key.to_string(), fresh.clone());
        fresh
    }
}

#[cfg(test)]
mod tests {
    use super::{Memo, MAX_ENTRIES, MAX_KEY_BYTES};

    #[test]
    fn answers_once_and_stays_bounded() {
        let memo: Memo<usize> = Memo::new();
        assert_eq!(memo.get("küche", || 1), 1);
        assert_eq!(memo.get("küche", || 2), 1);
        for index in 0..MAX_ENTRIES * 2 {
            memo.get(&index.to_string(), || index);
        }
        assert!(memo.seen.read().len() <= MAX_ENTRIES);
    }

    #[test]
    fn long_texts_are_not_kept() {
        let memo: Memo<usize> = Memo::new();
        let text = "x".repeat(MAX_KEY_BYTES + 1);
        assert_eq!(memo.get(&text, || 1), 1);
        assert_eq!(memo.get(&text, || 2), 2);
    }
}
