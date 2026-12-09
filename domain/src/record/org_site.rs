use super::identity::Identity;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrgSite {
    org_id: Identity,
    site_id: Option<Identity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrgContext {
    org_site: OrgSite,
    principal_id: Identity,
}
