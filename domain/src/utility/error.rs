use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum UtilityError {
    #[error("General Utility Error : {0}")]
    General(String),
    #[error(
        "Invalid slug format: '{0}'. Slugs must contain only lowercase alphanumeric characters and hyphens."
    )]
    SlugFormat(String),
    #[error("Empty Input For Slug")]
    SlugEmptyInput,
}
