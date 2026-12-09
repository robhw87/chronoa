use crate::records::error::RecordError;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecordKey {
    org_site: OrgSite,
    record_type: RecordType,
    record_id: RecordId,
}

impl RecordKey {
    pub fn new(org_site: OrgSite, record_type: RecordType, record_id: RecordId) -> Self;
    pub fn for_record(
        ctx: &crate::org_site::OrgContext,
        record_type: RecordType,
        record_id: RecordId,
    ) -> Self;
    pub fn org_site(&self) -> OrgSite;
    pub fn org_id(&self) -> OrgId;
    pub fn site_id(&self) -> SiteId;
    pub fn record_type(&self) -> &RecordType;
    pub fn record_id(&self) -> RecordId;
    pub fn root(&self) -> Option<RecordKey>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpectedVersion {
    NoStream,
    Exact(u64),
    Any,
}

impl ExpectedVersion {
    pub fn requires_current(&self) -> bool;
}
