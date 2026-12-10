// adapters/src/projection/org.rs
use std::sync::Arc;

use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::domain::records::{envelope::EventEnvelope, error::RecordError};
use crate::domain::organisation::OrganisationEvent;
use crate::services::bus::{BoxBusFuture, BusError, EventHandler};

pub struct OrgProjection {
    pool: PgPool,
}

impl OrgProjection {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn list_all(&self) -> Result<Vec<OrgRow>, sqlx::Error> {
        sqlx::query_as::<_, OrgRow>(
            r#"
            SELECT org_id, name, tier, max_users, max_sites, status, created_at
            FROM organisations_view
            ORDER BY created_at DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct OrgRow {
    pub org_id: uuid::Uuid,
    pub name: String,
    pub tier: String,
    pub max_users: i32,
    pub max_sites: i32,
    pub status: String,
    pub created_at: OffsetDateTime,
}

impl EventHandler for OrgProjection {
    fn handle(&self, event: &EventEnvelope) -> BoxBusFuture<'_, ()> {
        let pool = self.pool.clone();
        let event = event.clone();
        Box::pin(async move {
            let stored = event.decode::<OrganisationEvent>()
                .map_err(|e| BusError::Delivery(e.to_string()))?;
            match stored.event {
                OrganisationEvent::OrgCreated { org_id, name, max_users, max_sites, at } => {
                    sqlx::query(
                        r#"
                        INSERT INTO organisations_view (org_id, name, tier, max_users, max_sites, status, created_at)
                        VALUES ($1, $2, $3, $4, $5, 'active', $6)
                        ON CONFLICT (org_id) DO UPDATE SET
                            name = EXCLUDED.name, max_users = EXCLUDED.max_users,
                            max_sites = EXCLUDED.max_sites
                        "#,
                    )
                    .bind(org_id.as_uuid())
                    .bind(&name)
                    .bind("basic")
                    .bind(max_users as i32)
                    .bind(max_sites as i32)
                    .bind(at)
                    .execute(&pool)
                    .await
                    .map_err(|e| BusError::Delivery(e.to_string()))?;
                }
                OrganisationEvent::OrgLimitsChanged { max_users, max_sites, .. } => {
                    sqlx::query(
                        r#"
                        UPDATE organisations_view
                        SET max_users = $1, max_sites = $2
                        WHERE org_id = $3
                        "#,
                    )
                    .bind(max_users as i32)
                    .bind(max_sites as i32)
                    .bind(stored.key.record_id().as_uuid())
                    .execute(&pool)
                    .await
                    .map_err(|e| BusError::Delivery(e.to_string()))?;
                }
            }
            Ok(())
        })
    }
}
