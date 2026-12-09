pub mod cms;
pub mod db_pool;
pub mod error;
pub mod event_store;
use crate::cache::Cacheable;
pub use db_pool::AppDbPool;
pub use error::DbError;

pub trait DatabaseCacheable: Cacheable + Sized {
    fn fetch_db(
        db_pool: AppDbPool,
    ) -> impl std::future::Future<Output = Result<Vec<Self>, DbError>> + Send;
}
