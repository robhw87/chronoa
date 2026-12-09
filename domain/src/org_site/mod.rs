pub mod error;
pub mod org;
pub mod site;
pub use error::OrgSiteError;
pub use org::OrgId;
pub use site::SiteId;
use uuid::Uuid;

/// This is what lives in StreamKey and in the event row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrgSite {
    org_id: OrgId,
    site_id: Option<SiteId>,
}

impl OrgSite {
    pub fn new(org_id: OrgId, site_id: SiteId) -> Self {
        Self { org_id, site_id }
    }
    pub fn org_id(&self) -> OrgId {
        self.org_id
    }
    pub fn site_id(&self) -> SiteId {
        self.site_id
    }
}

#[derive(Debug, Clone)]
pub struct OrgContext {
    org_site: OrgSite,
    principal_id: Uuid,
}

impl OrgContext {
    pub fn from_claims(
        org_id: Uuid,
        site_id: Uuid,
        principal_id: Uuid,
    ) -> Result<Self, OrgSiteError> {
        if principal_id.is_nil() {
            return Err(OrgSiteError::InvalidPrincipal);
        }
        Ok(Self {
            org_site: OrgSite::new(OrgId::new(org_id), SiteId::new(site_id)),
            principal_id,
        })
    }
    pub fn org_site(&self) -> OrgSite {
        self.org_site
    }
    pub fn principal_id(&self) -> Uuid {
        self.principal_id
    }
}
