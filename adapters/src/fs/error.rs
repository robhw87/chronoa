use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FsError {
    #[error("File I/O error: {0}")]
    IoError(#[from] std::io::Error),
    #[error("Path not found: {path}")]
    NotFound {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Permission denied: {path}")]
    PermissionDenied {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Not a directory: {path}")]
    NotADirectory { path: PathBuf },
    #[error("Failed to read directory {path}")]
    ReadFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Failed to create directory '{path}': {source}")]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("Failed to write file '{path}': {source}")]
    WriteFile {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("Empty Data")]
    EmptyData,
    #[error("Serde Serialize failed: {0}")]
    SerdeSerialize(#[from] serde_json::Error),
}

impl FsError {
    pub fn write_file(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| FsError::WriteFile { path, source }
    }

    pub fn create_dir(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| FsError::CreateDir { path, source }
    }
}
