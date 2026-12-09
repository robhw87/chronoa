// services/bus.rs
use std::sync::Arc;

use crate::domain::records::envelope::EventEnvelope;

#[derive(Debug, thiserror::Error)]
pub enum BusError {
    #[error("delivery failed: {0}")]
    Delivery(String),
}

pub type BoxBusFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, BusError>> + Send + 'a>>;

pub trait EventBus: Send + Sync {
    fn publish(&self, events: &[EventEnvelope]) -> BoxBusFuture<'_, ()>;
}

pub trait EventHandler: Send + Sync {
    fn handle(&self, event: &EventEnvelope) -> BoxBusFuture<'_, ()>;
}
