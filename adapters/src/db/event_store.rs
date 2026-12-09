use std::collections::HashMap;

use sqlx::{PgPool, Row};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::domain::identity::Identity;
use crate::domain::org_site::OrgSite;
use crate::domain::records::{
    envelope::EventEnvelope,
    key::RecordKey,
    stream::{ExpectedVersion, RecordType},
};
use crate::services::store::{BoxStoreFuture, EventStore, StoreError};

pub struct PostgresEventStore {
    pool: PgPool,
}

impl PostgresEventStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

fn row_to_envelope(row: &sqlx::postgres::PgRow) -> Result<EventEnvelope, StoreError> {
    let org_id: Uuid = row
        .try_get("org_id")
        .map_err(|e| StoreError::Backend(e.to_string()))?;
    let site_id: Option<Uuid> = row
        .try_get("site_id")
        .map_err(|e| StoreError::Backend(e.to_string()))?;
    let record_type: String = row
        .try_get("record_type")
        .map_err(|e| StoreError::Backend(e.to_string()))?;
    let record_id: Uuid = row
        .try_get("record_id")
        .map_err(|e| StoreError::Backend(e.to_string()))?;

    let org_site = match site_id {
        Some(s) => OrgSite::site(Identity::new(org_id), Identity::new(s)),
        None => OrgSite::org(Identity::new(org_id)),
    };
    let key = RecordKey::new(
        org_site,
        RecordType::parse(&record_type).map_err(|e| StoreError::Backend(e.to_string()))?,
        Identity::new(record_id),
    )
    .map_err(|e| StoreError::Backend(e.to_string()))?;

    Ok(EventEnvelope {
        event_id: row
            .try_get("event_id")
            .map_err(|e| StoreError::Backend(e.to_string()))?,
        key,
        sequence_number: row
            .try_get::<i64, _>("sequence_number")
            .map_err(|e| StoreError::Backend(e.to_string()))? as u64,
        event_type: row
            .try_get("event_type")
            .map_err(|e| StoreError::Backend(e.to_string()))?,
        event_version: row
            .try_get::<i32, _>("event_version")
            .map_err(|e| StoreError::Backend(e.to_string()))? as u32,
        occurred_at: row
            .try_get("occurred_at")
            .map_err(|e| StoreError::Backend(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| StoreError::Backend(e.to_string()))?,
        payload: row
            .try_get("payload")
            .map_err(|e| StoreError::Backend(e.to_string()))?,
        metadata: row
            .try_get("metadata")
            .map_err(|e| StoreError::Backend(e.to_string()))?,
    })
}

impl EventStore for PostgresEventStore {
    fn load(
        &self,
        keys: &[RecordKey],
    ) -> BoxStoreFuture<'_, HashMap<RecordKey, Vec<EventEnvelope>>> {
        let pool = self.pool.clone();
        let keys = keys.to_vec();
        Box::pin(async move {
            let mut out: HashMap<RecordKey, Vec<EventEnvelope>> = HashMap::new();
            if keys.is_empty() {
                return Ok(out);
            }

            let mut org_ids = Vec::with_capacity(keys.len());
            let mut site_ids: Vec<Option<Uuid>> = Vec::with_capacity(keys.len());
            let mut record_types = Vec::with_capacity(keys.len());
            let mut record_ids = Vec::with_capacity(keys.len());

            for k in &keys {
                org_ids.push(k.org_site().org_id().as_uuid());
                site_ids.push(k.org_site().site_id().map(|s| s.as_uuid()));
                record_types.push(k.record_type().as_str().to_string());
                record_ids.push(k.record_id().as_uuid());
            }

            let rows = sqlx::query(
                r#"
                SELECT event_id, org_id, site_id, record_type, record_id, sequence_number,
                       event_type, event_version, occurred_at, created_at, payload, metadata
                FROM chronoa.main
                WHERE (org_id, site_id, record_type, record_id) IN (
                    SELECT * FROM UNNEST($1::uuid[], $2::uuid[], $3::text[], $4::uuid[])
                )
                ORDER BY org_id, site_id, record_type, record_id, sequence_number
                "#,
            )
            .bind(&org_ids)
            .bind(&site_ids)
            .bind(&record_types)
            .bind(&record_ids)
            .fetch_all(&pool)
            .await
            .map_err(|e| StoreError::Backend(e.to_string()))?;

            for row in &rows {
                let env = row_to_envelope(row)?;
                out.entry(env.key.clone()).or_default().push(env);
            }

            for k in &keys {
                out.entry(k.clone()).or_default();
            }
            Ok(out)
        })
    }

    fn append(
        &self,
        key: &RecordKey,
        expected: ExpectedVersion,
        events: &[EventEnvelope],
    ) -> BoxStoreFuture<'_, Vec<EventEnvelope>> {
        let pool = self.pool.clone();
        let key = key.clone();
        let events = events.to_vec();
        Box::pin(async move {
            let mut tx = pool
                .begin()
                .await
                .map_err(|e| StoreError::Backend(e.to_string()))?;

            let row = sqlx::query(
                r#"
                SELECT COALESCE(MAX(sequence_number), 0) AS current
                FROM chronoa.main
                WHERE org_id = $1 AND site_id IS NOT DISTINCT FROM $2
                  AND record_type = $3 AND record_id = $4
                "#,
            )
            .bind(key.org_site().org_id().as_uuid())
            .bind(key.org_site().site_id().map(|s| s.as_uuid()))
            .bind(key.record_type().as_str())
            .bind(key.record_id().as_uuid())
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| StoreError::Backend(e.to_string()))?;

            let current: i64 = row
                .try_get("current")
                .map_err(|e| StoreError::Backend(e.to_string()))?;
            let current = current as u64;

            let matches = match expected {
                ExpectedVersion::NoStream => current == 0,
                ExpectedVersion::Exact(v) => current == v,
                ExpectedVersion::Any => true,
            };
            if !matches {
                return Err(StoreError::Concurrency {
                    expected: current,
                    actual: current,
                });
            }

            let mut stored = Vec::with_capacity(events.len());
            for (i, ev) in events.iter().enumerate() {
                let seq = current + 1 + i as u64;
                let event_id = Uuid::now_v7();
                let created_at = OffsetDateTime::now_utc();
                let event_id_out: Uuid = sqlx::query_scalar(
                    r#"
                    INSERT INTO chronoa.main
                        (event_id, org_id, site_id, record_type, record_id, sequence_number,
                         event_type, event_version, occurred_at, payload, metadata, created_at)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                    RETURNING event_id
                    "#,
                )
                .bind(event_id)
                .bind(key.org_site().org_id().as_uuid())
                .bind(key.org_site().site_id().map(|s| s.as_uuid()))
                .bind(key.record_type().as_str())
                .bind(key.record_id().as_uuid())
                .bind(seq as i64)
                .bind(&ev.event_type)
                .bind(ev.event_version as i32)
                .bind(ev.occurred_at)
                .bind(&ev.payload)
                .bind(&ev.metadata)
                .bind(created_at)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| {
                    if let sqlx::Error::Database(db) = &e {
                        if db.code().as_deref() == Some("23505") {
                            return StoreError::Concurrency {
                                expected: current,
                                actual: seq.saturating_sub(1),
                            };
                        }
                    }
                    StoreError::Backend(e.to_string())
                })?;

                let mut out = ev.clone();
                out.event_id = event_id_out;
                out.sequence_number = seq;
                out.created_at = created_at;
                stored.push(out);
            }

            tx.commit()
                .await
                .map_err(|e| StoreError::Backend(e.to_string()))?;
            Ok(stored)
        })
    }

    fn current_version(&self, key: &RecordKey) -> BoxStoreFuture<'_, u64> {
        let pool = self.pool.clone();
        let key = key.clone();
        Box::pin(async move {
            let row = sqlx::query(
                r#"
                SELECT COALESCE(MAX(sequence_number), 0) AS current
                FROM chronoa.main
                WHERE org_id = $1 AND site_id IS NOT DISTINCT FROM $2
                  AND record_type = $3 AND record_id = $4
                "#,
            )
            .bind(key.org_site().org_id().as_uuid())
            .bind(key.org_site().site_id().map(|s| s.as_uuid()))
            .bind(key.record_type().as_str())
            .bind(key.record_id().as_uuid())
            .fetch_one(&pool)
            .await
            .map_err(|e| StoreError::Backend(e.to_string()))?;
            let current: i64 = row
                .try_get("current")
                .map_err(|e| StoreError::Backend(e.to_string()))?;
            Ok(current as u64)
        })
    }
}
