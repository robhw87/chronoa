// adapters/src/bus/postgres_notify.rs
use std::sync::Arc;

use sqlx::PgPool;

use crate::domain::records::envelope::EventEnvelope;
use crate::services::bus::{BoxBusFuture, BusError, EventBus, EventHandler};

pub struct PostgresNotifyBus {
    pool: PgPool,
    handlers: Arc<tokio::sync::RwLock<Vec<Arc<dyn EventHandler>>>>,
    channel: String,
}

impl PostgresNotifyBus {
    pub fn new(pool: PgPool, channel: impl Into<String>) -> Self {
        Self {
            pool,
            handlers: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            channel: channel.into(),
        }
    }

    pub fn subscribe(&self, handler: Arc<dyn EventHandler>) {
        let handlers = self.handlers.clone();
        tokio::spawn(async move {
            handlers.write().await.push(handler);
        });
    }
}

impl EventBus for PostgresNotifyBus {
    fn publish(&self, events: &[EventEnvelope]) -> BoxBusFuture<'_, ()> {
        let pool = self.pool.clone();
        let channel = self.channel.clone();
        let events = events.to_vec();
        Box::pin(async move {
            let payload = serde_json::to_string(&events)
                .map_err(|e| BusError::Delivery(e.to_string()))?;
            sqlx::query("SELECT pg_notify($1, $2)")
                .bind(&channel)
                .bind(&payload)
                .execute(&pool)
                .await
                .map_err(|e| BusError::Delivery(e.to_string()))?;
            Ok(())
        })
    }
}
