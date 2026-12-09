use super::FsError;
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
use tokio::fs;

pub async fn json_import<T>(dir: &str, filename: &str) -> Result<Option<T>, FsError>
where
    T: DeserializeOwned,
{
    let path = Path::new(dir).join(filename);

    let content = match fs::read_to_string(&path).await {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };

    let value = serde_json::from_str::<T>(&content)?;
    Ok(Some(value))
}

pub async fn json_export<T>(dir: &str, filename: &str, value: &T) -> Result<(), FsError>
where
    T: Serialize,
{
    let dir_path = Path::new(dir);
    fs::create_dir_all(dir_path).await?;
    let key = format!("{}.json", filename);
    let final_path = dir_path.join(key);
    let tmp_path = dir_path.join(format!(".{filename}.tmp"));

    let json = serde_json::to_string_pretty(value)?;

    fs::write(&tmp_path, json.as_bytes()).await?;
    fs::rename(&tmp_path, &final_path).await?;

    Ok(())
}
