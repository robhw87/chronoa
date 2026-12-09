use adapters;
use domain;
use services;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Error : {0}")]
    GeneralError(String),
    #[error("File Read error: {0}")]
    FsError(#[from] adapters::fs::FsError),
    #[error("File Read error: {0}")]
    ClassifyError(#[from] domain::content_validation::ContentError),
    #[error("Redis Cache error: {0}")]
    CacheError(#[from] adapters::cache::CacheError),
    #[error("Config error: {0}")]
    ConfigError(#[from] adapters::config::ConfigError),
    #[error("Database Connection error: {0}")]
    DbError(#[from] adapters::db::DbError),
    #[error("Scan Service Error: {0}")]
    ScanError(#[from] domain::scan::error::ScanError),
}
