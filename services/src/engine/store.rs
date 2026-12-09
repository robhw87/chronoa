// services/store.rs
use std::collections::HashMap;

use uuid::Uuid;

use crate::domain::records::{
    envelope::EventEnvelope,
    error::RecordError,
    key::RecordKey,
    stream::ExpectedVersion,
};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("concurrency conflict: expected {expected}, actual {actual}")]
    Concurrency { expected: u64, actual: u64 },

    #[error("stream not found: {0:?}")]
    NotFound(String),

    #[error("storage backend error: {0}")]
    Backend(String),
}

impl From<StoreError> for RecordError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Concurrency { expected, actual } => RecordError::Concurrency { expected, actual },
            StoreError::NotFound(s) => RecordError::NotFound(s),
            StoreError::Backend(s) => RecordError::Storage(s),
        }
    }
}

pub type BoxStoreFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, StoreError>> + Send + 'a>>;

pub trait EventStore: Send + Sync {
    fn load(&self, keys: &[RecordKey]) -> BoxStoreFuture<'_, HashMap<RecordKey, Vec<EventEnvelope>>>;

    fn append(
        &self,
        key: &RecordKey,
        expected: ExpectedVersion,
        events: &[EventEnvelope],
    ) -> BoxStoreFuture<'_, Vec<EventEnvelope>>;

    fn current_version(&self, key: &RecordKey) -> BoxStoreFuture<'_, u64>;
}
