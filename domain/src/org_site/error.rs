use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OrgSiteError {
    #[error("General Utility Error : {0}")]
    General(String),
    #[error("Empty Input For Slug")]
    UtilityError(#[from] crate::UtilityError),
}
