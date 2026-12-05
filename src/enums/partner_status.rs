/// Status of an MMS partner (PHP `PartnerStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartnerStatus {
    New,
    Active,
    Blocked,
}

impl PartnerStatus {
    pub fn try_from_str(value: &str) -> Option<Self> {
        match value {
            "New" => Some(Self::New),
            "Active" => Some(Self::Active),
            "Blocked" => Some(Self::Blocked),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Active => "Active",
            Self::Blocked => "Blocked",
        }
    }
}
