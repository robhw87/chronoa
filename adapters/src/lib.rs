pub mod cache;
pub mod clock;
pub mod config;
pub mod db;
pub mod fs;
pub mod telemetry;
pub use clock::AppClock;
pub use config::AppConfig;
pub use telemetry::telemetry;

#[derive(Debug)]
pub struct AppState {
    pub cache: cache::CacheEngine,
    pub db: db::AppDbPool,
    pub clock: clock::AppClock,
}
