use crate::records::stream::{RecordType, StreamKey};
use time::OffsetDateTime;
use uuid::Uuid;

pub trait RecordEvent:
    Clone + Send + Sync + serde::Serialize + serde::de::DeserializeOwned + std::fmt::Debug
{
    fn event_type(&self) -> &'static str;
    fn event_version(&self) -> u32 {
        1
    }
    fn occurred_at(&self) -> OffsetDateTime;
}

#[derive(Debug, Clone)]
pub struct StoredEvent<E> {
    pub event_id: Uuid,
    pub record_key: RecordKey,
    pub sequence_number: u64,
    pub event_type: String,
    pub event_version: u32,
    pub occurred_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub event: E,
}

impl<E: RecordEvent> StoredEvent<E> {
    pub fn record_type(&self) -> &RecordType;
    pub fn event_type_str(&self) -> &str;
}

#[derive(Debug, Clone)]
pub struct Envelope {
    pub event_id: Uuid,
    pub record_key: RecordKey,
    pub sequence_number: u64,
    pub event_type: String,
    pub event_version: u32,
    pub occurred_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
    pub payload: serde_json::Value,
}
