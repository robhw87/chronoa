// records/stored_event.rs
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::records::{
    envelope::EventEnvelope,
    error::RecordError,
    event::RecordEvent,
    key::RecordKey,
};

#[derive(Debug, Clone)]
pub struct StoredEvent<E> {
    pub event_id: Uuid,
    pub key: RecordKey,
    pub sequence_number: u64,
    pub event_type: String,
    pub event_version: u32,
    pub occurred_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub event: E,
}

impl<E: RecordEvent> StoredEvent<E> {
    pub fn into_envelope(self, metadata: Value) -> Result<EventEnvelope, RecordError> {
        EventEnvelope::from_event(
            self.event_id,
            self.key,
            self.sequence_number,
            &self.event,
            metadata,
        )
    }
}
