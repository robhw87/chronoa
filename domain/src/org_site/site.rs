use crate::utility::Slugify;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SiteId(Uuid);

impl SiteId {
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
// for site the detail is more about the company, for example the enterprise legal number,
// addresses, email, base on each sites
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Site {
    pub id: SiteId,
    pub org_id: OrgId,
    pub name: String, // "main", "site_new_york"
    pub slug: Slugify,
    pub kind: SiteKind,
    pub status: SiteStatus,
    pub address: Address,
    pub contacts: Vec<Contact>, // email, phone, etc.
    pub timezone: Option<String>,
}
impl Site {
    pub fn new(input: impl AsRef<str>) -> Result<Self, &'static str> {
        Ok(Self(Slugify::new(input)?))
    }

    pub fn main() -> Self {
        Self(Slugify::new("HQ"))
    }

    pub fn as_str(&self) -> &str {
        &self.as_str()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub line1: String,
    pub line2: Option<String>,
    pub city: String,
    pub region: Option<String>,
    pub postal_code: String,
    pub country: String,
}

/// A way to reach someone. Not just email — phone, fax, etc.
pub struct Contact {
    pub kind: ContactKind,
    pub value: String,         // validated per kind
    pub label: Option<String>, // "billing", "ops", "after-hours"
}

pub enum ContactKind {
    Email,
    Phone,
    Fax,
}

// What role this site plays.
pub enum SiteKind {
    Headquarters, // the "main" site
    Warehouse,
    Factory,
    Office,
    Retail,
}

pub enum SiteStatus {
    Active,
    Inactive, // closed but history retained
}
