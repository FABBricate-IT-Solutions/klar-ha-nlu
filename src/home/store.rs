use crate::types::{EntityState, HomeGraph};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct HomeStore {
    inner: Arc<Mutex<Arc<HomeGraph>>>,
    live_states: Arc<RwLock<HashMap<String, EntityState>>>,
}

impl HomeStore {
    pub fn new(mut graph: HomeGraph) -> Self {
        let initial = std::mem::take(&mut graph.states);
        let live_states = Arc::new(RwLock::new(initial));
        graph.live_states = Some(Arc::clone(&live_states));
        Self { inner: Arc::new(Mutex::new(Arc::new(graph))), live_states }
    }

    pub async fn snapshot(&self) -> Arc<HomeGraph> {
        self.inner.lock().await.clone()
    }

    pub async fn replace(&self, mut graph: HomeGraph) {
        let next_states = std::mem::take(&mut graph.states);
        *self.live_states.write().unwrap_or_else(|e| e.into_inner()) = next_states;
        graph.live_states = Some(Arc::clone(&self.live_states));
        *self.inner.lock().await = Arc::new(graph);
    }

    pub async fn edit<T>(&self, edit: impl FnOnce(&mut HomeGraph) -> T) -> T {
        let mut guard = self.inner.lock().await;
        let mut next = (**guard).clone();
        next.live_states = Some(Arc::clone(&self.live_states));
        let out = edit(&mut next);
        *guard = Arc::new(next);
        out
    }

    /// Update changed entity live states in-place without cloning `HomeGraph` or its `LabelIndex`.
    pub fn patch_states(&self, updates: Vec<(String, Option<EntityState>)>) -> usize {
        let mut states = self.live_states.write().unwrap_or_else(|e| e.into_inner());
        let mut count = 0usize;
        for (eid, next) in updates {
            match next {
                Some(st) => {
                    states.insert(eid, st);
                }
                None => {
                    states.remove(&eid);
                }
            }
            count += 1;
        }
        count
    }
}
