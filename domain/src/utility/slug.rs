use super::UtilityError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
pub struct Slugify(String);

impl Slugify {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, UtilityError> {
        let trimmed = raw.trim().to_lowercase();
        if trimmed.is_empty() {
            Err(UtilityError::SlugEmptyInput)
        } else {
            let sluggify = trimmed.replace(' ', "_");
            if !sluggify.chars().all(|c| c.is_alphanumeric() || c == '_') {
                Err(UtilityError::SlugFormat(format!("{:?}", raw)))
            } else {
                Ok(Self(sluggify))
            }
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
