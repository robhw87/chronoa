// services/in_memory.rs
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::domain::records::{
    envelope::EventEnvelope,
    key::RecordKey,
    stream::ExpectedVersion,
};
use crate::services::{
    bus::{BusError, EventBus, EventHandler, BoxBusFuture},
    store::{EventStore, StoreError, BoxStoreFuture},
};

#[derive(Default)]
pub struct InMemoryStore {
    streams: Mutex<HashMap<RecordKey, Vec<EventEnvelope>>>,
}

impl EventStore for InMemoryStore {
    fn load(&self, keys: &[RecordKey]) -> BoxStoreFuture<'_, HashMap<RecordKey, Vec<EventEnvelope>>> {
        let streams = self.streams.lock().unwrap();
        let out = keys.iter().map(|k| (k.clone(), streams.get(k).cloned().unwrap_or_default())).collect();
        Box::pin(async move { Ok(out) })
    }

    fn append(
        &self,
        key: &RecordKey,
        expected: ExpectedVersion,
        events: &[EventEnvelope],
    ) -> BoxStoreFuture<'_, Vec<EventEnvelope>> {
        let mut streams = self.streams.lock().unwrap();
        let current = streams.get(key).map(|v| v.len() as u64).unwrap_or(0);
        let matches = match expected {
            ExpectedVersion::NoStream => current == 0,
            ExpectedVersion::Exact(v) => current == v,
            ExpectedVersion::Any => true,
        };
        if !matches {
            return Box::pin(async move { Err(StoreError::Concurrency { expected: current, actual: current }) });
        }
        let mut stored = Vec::with_capacity(events.len());
        for (i, ev) in events.iter().enumerate() {
            let mut e = ev.clone();
            e.sequence_number = current + 1 + i as u64;
            stored.push(e.clone());
            streams.entry(key.clone()).or_default().push(e);
        }
        Box::pin(async move { Ok(stored) })
    }

    fn current_version(&self, key: &RecordKey) -> BoxStoreFuture<'_, u64> {
        let streams = self.streams.lock().unwrap();
        let v = streams.get(key).map(|v| v.len() as u64).unwrap_or(0);
        Box::pin(async move { Ok(v) })
    }
}

#[derive(Default)]
pub struct InProcessBus {
    handlers: Mutex<Vec<Arc<dyn EventHandler>>>,
}

impl InProcessBus {
    pub fn new() -> Self { Self::default() }

    pub fn subscribe(&self, handler: Arc<dyn EventHandler>) {
        self.handlers.lock().unwrap().push(handler);
    }
}

impl EventBus for InProcessBus {
    fn publish(&self, events: &[EventEnvelope]) -> BoxBusFuture<'_, ()> {
        let handlers = self.handlers.lock().unwrap().clone();
        let events = events.to_vec();
        Box::pin(async move {
            for h in handlers {
                for e in &events {
                    h.handle(e).await?;
                }
            }
            Ok(())
        })
    }
}
