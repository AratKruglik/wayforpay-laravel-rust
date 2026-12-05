/// Status of an MMS partner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartnerStatus {
    /// A partner that was just registered.
    New,
    /// A partner that can take payments.
    Active,
    /// A partner that was blocked.
    Blocked,
}

impl PartnerStatus {
    /// Parses the wire value, or `None` when it is unknown.
    pub fn try_from_str(value: &str) -> Option<Self> {
        match value {
            "New" => Some(Self::New),
            "Active" => Some(Self::Active),
            "Blocked" => Some(Self::Blocked),
            _ => None,
        }
    }

    /// The wire value.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Active => "Active",
            Self::Blocked => "Blocked",
        }
    }
}
