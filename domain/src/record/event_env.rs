// records/envelope.rs
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::record::{error::RecordError, record_event::RecordEvent, record_key::RecordKey};

#[derive(Debug, Clone)]
pub struct EventEnvelope {
    pub event_id: Uuid,
    pub key: RecordKey,
    pub sequence_number: u64,
    pub event_type: String,
    pub event_version: u32,
    pub occurred_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub payload: Value,
    pub metadata: Value,
}

impl EventEnvelope {
    pub fn from_event<E: RecordEvent>(
        event_id: Uuid,
        key: RecordKey,
        sequence_number: u64,
        event: &E,
        metadata: Value,
    ) -> Result<Self, RecordError> {
        let payload = serde_json::to_value(event)
            .map_err(|e| RecordError::Storage(format!("serialize event: {e}")))?;
        Ok(Self {
            event_id,
            key,
            sequence_number,
            event_type: event.event_type().to_string(),
            event_version: event.event_version(),
            occurred_at: event.occurred_at(),
            created_at: OffsetDateTime::now_utc(),
            payload,
            metadata,
        })
    }

    pub fn decode<E: RecordEvent>(&self) -> Result<StoredEvent<E>, RecordError> {
        let event: E = serde_json::from_value(self.payload.clone()).map_err(|e| {
            RecordError::Storage(format!(
                "deserialize {} v{}: {e}",
                self.event_type, self.event_version
            ))
        })?;
        Ok(StoredEvent {
            event_id: self.event_id,
            key: self.key.clone(),
            sequence_number: self.sequence_number,
            event_type: self.event_type.clone(),
            event_version: self.event_version,
            occurred_at: self.occurred_at,
            created_at: self.created_at,
            event,
        })
    }
}
