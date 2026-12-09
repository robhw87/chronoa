use super::error::CacheError;
use crate::AppConfig;
use deadpool_redis::{Config, Pool, Runtime};
use postcard::{from_bytes, to_allocvec};
use redis::AsyncCommands;
use serde::{Serialize, de::DeserializeOwned};
use tracing::{debug, error};

#[derive(Debug, Clone)]
pub struct CacheEngine(Pool);

impl CacheEngine {
    pub async fn new(config: &AppConfig) -> Result<Self, CacheError> {
        let cfg = Config::from_url(config.redis_url.clone());
        let pool = cfg.create_pool(Some(Runtime::Tokio1))?;
        Ok(CacheEngine(pool))
    }

    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, CacheError> {
        let mut conn = self.0.get().await.map_err(CacheError::CachePoolError)?;
        let value: Option<Vec<u8>> = conn
            .get(key)
            .await
            .map_err(CacheError::RedisExecutionFailed)?;
        match value {
            Some(bytes) => {
                match from_bytes(&bytes) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) => {
                        error!(?e, key, "cache deserialize failed; treating as miss");
                        Ok(None) // ← let the caller recompute
                    }
                }
            }
            None => Ok(None),
        }
    }

    pub async fn set<T: Serialize>(
        &self,
        key: &str,
        value: &T,
        ttl: u64,
    ) -> Result<bool, CacheError> {
        debug!("testing info");
        let bytes = to_allocvec(value).map_err(CacheError::SerializationFailed)?;
        let mut conn = self.0.get().await.map_err(CacheError::CachePoolError)?;
        let status: String = conn
            .set_ex(key, bytes, ttl)
            .await
            .map_err(CacheError::RedisExecutionFailed)?;
        debug!(?status, key, "Caching status");
        Ok(true)
    }

    pub async fn set_permanent<T: Serialize>(
        &self,
        key: &str,
        value: &T,
    ) -> Result<bool, CacheError> {
        let bytes = to_allocvec(value).map_err(CacheError::SerializationFailed)?;
        let mut conn = self.0.get().await.map_err(CacheError::CachePoolError)?;
        let status: String = conn
            .set(key, bytes)
            .await
            .map_err(CacheError::RedisExecutionFailed)?;
        debug!(?status, key, "Perma Cache");
        Ok(true)
    }
    pub async fn del(&self, key: &str) -> Result<(), CacheError> {
        let mut conn = self.0.get().await.map_err(CacheError::CachePoolError)?;

        let _: () = conn
            .del(key)
            .await
            .map_err(CacheError::RedisExecutionFailed)?;

        Ok(())
    }
}
