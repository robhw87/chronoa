// adapters/src/bus/in_process.rs
use std::sync::{Arc, Mutex};

use crate::domain::records::envelope::EventEnvelope;
use crate::services::bus::{BoxBusFuture, BusError, EventBus, EventHandler};

#[derive(Default)]
pub struct InProcessBus {
    handlers: Mutex<Vec<Arc<dyn EventHandler>>>,
}

impl InProcessBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self, handler: Arc<dyn EventHandler>) {
        self.handlers.lock().unwrap().push(handler);
    }
}

impl EventBus for InProcessBus {
    fn publish(&self, events: &[EventEnvelope]) -> BoxBusFuture<'_, ()> {
        let handlers = self.handlers.lock().unwrap().clone();
        let events = events.to_vec();
        Box::pin(async move {
            for handler in handlers {
                for event in &events {
                    handler.handle(event).await?;
                }
            }
            Ok(())
        })
    }
}
