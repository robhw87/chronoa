#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[serde(transparent)]
pub struct RecordType(String);

impl RecordType {
    pub fn parse(raw: &str) -> Result<Self, RecordError> {
        let (domain, sub) = raw.split_once('|').ok_or(RecordError::InvalidRecordType)?;
        if domain.is_empty() || sub.is_empty() || raw.contains("||") {
            return Err(RecordError::InvalidRecordType);
        }
        Ok(Self(raw.to_string()))
    }
    pub fn domain(&self) -> &str {
        self.0.split_once('|').unwrap().0
    }
    pub fn subdomain(&self) -> &str {
        self.0.split_once('|').unwrap().1
    }
    pub fn is_root(&self) -> bool {
        self.subdomain() == "main"
    }
    pub fn as_str(&self) -> &str;
}


