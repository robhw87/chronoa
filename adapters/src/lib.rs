pub mod clock;
pub mod config;
pub mod db;
pub mod telemetry;
pub use clock::AppClock;
pub use config::AppConfig;
pub use telemetry::telemetry;

#[derive(Debug)]
pub struct AppState {
    pub pg: db::AppDbPool,
    pub clock: clock::AppClock,
}
