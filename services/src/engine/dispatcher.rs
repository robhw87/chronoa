// services/dispatcher.rs
use std::sync::Arc;

use serde_json::Value;
use uuid::Uuid;

use crate::domain::records::{
    envelope::EventEnvelope,
    error::RecordError,
    key::RecordKey,
    record::{NonEmpty, Record},
    stored_event::StoredEvent,
    stream::ExpectedVersion,
};
use crate::services::{bus::EventBus, store::EventStore};

pub struct CommandDispatcher {
    store: Arc<dyn EventStore>,
    bus: Arc<dyn EventBus>,
}

impl CommandDispatcher {
    pub fn new(store: Arc<dyn EventStore>, bus: Arc<dyn EventBus>) -> Self {
        Self { store, bus }
    }

    pub async fn dispatch<R: Record>(
        &self,
        key: &RecordKey,
        expected: ExpectedVersion,
        cmd: &R::Command,
        metadata: Value,
    ) -> Result<Vec<StoredEvent<R::Event>>, RecordError> {
        let mut loaded = self.store.load(std::slice::from_ref(key)).await?;
        let raw = loaded.remove(key).unwrap_or_default();

        let mut record = R::default();
        for env in &raw {
            let stored: StoredEvent<R::Event> = env.decode()?;
            record.apply(&stored.event);
        }

        if record.is_retired() {
            return Err(RecordError::Retired(format!("{:?}", key.record_type())));
        }

        let new: NonEmpty<R::Event> = record.handle(cmd).map_err(Into::into)?;

        let base_seq = raw.last().map(|e| e.sequence_number).unwrap_or(0);
        let mut envelopes = Vec::with_capacity(new.len());
        for (i, event) in new.iter().enumerate() {
            envelopes.push(EventEnvelope::from_event(
                Uuid::now_v7(),
                key.clone(),
                base_seq + 1 + i as u64,
                event,
                metadata.clone(),
            )?);
        }

        let stored = self.store.append(key, expected, &envelopes).await?;
        self.bus
            .publish(&stored)
            .await
            .map_err(|e| RecordError::Storage(e.to_string()))?;

        let mut out = Vec::with_capacity(stored.len());
        for env in &stored {
            out.push(env.decode::<R::Event>()?);
        }
        Ok(out)
    }
}
