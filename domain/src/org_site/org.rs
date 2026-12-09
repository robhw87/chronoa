use crate::utility::Slugify;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrgId(Uuid);

impl OrgId {
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
    pub fn as_uuid(&self) -> Uuid {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Organisation {
    pub id: OrgId,
    pub name: String,
    pub slug: Slugify,
    pub max_sites: u32,
    pub client_level: ClientLevel,
    pub max_users: u32,
    pub status: OrgStatus,
    pub contracted_at: OffsetDateTime,
    pub expires_at: Option<OffsetDateTime>,
}
pub enum ClientLevel {
    Trial,
    Basic,
    Standard,
    Enterprise,
    Custom(String),
}

pub enum OrgStatus {
    Active,
    Suspended,
    Cancelled,
}

impl Organisation {
    pub fn new(input: impl AsRef<str>) -> Result<Self, &'static str> {
        Ok(Self(Slugify::new(input)?))
    }

    pub fn as_str(&self) -> &str {
        &self.as_str()
    }

    pub fn main_site(&self) -> Result<OrgSite, &'static str> {
        Ok(OrgSite {
            org: self.clone(),
            site: Site::new("HQ")?,
        })
    }

    pub fn with_site(&self, site: impl AsRef<str>) -> Result<OrgSite, &'static str> {
        Ok(OrgSite {
            org: self.clone(),
            site: Site::new(site)?,
        })
    }
}
