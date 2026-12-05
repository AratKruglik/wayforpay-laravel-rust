/// Compensation destination of an MMS partner (PHP `CompensationType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompensationType {
    Card,
    Account,
}

impl CompensationType {
    pub fn try_from_str(value: &str) -> Option<Self> {
        match value {
            "card" => Some(Self::Card),
            "account" => Some(Self::Account),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Account => "account",
        }
    }
}
