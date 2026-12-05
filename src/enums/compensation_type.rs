/// Compensation destination of an MMS partner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompensationType {
    /// A payout to a card.
    Card,
    /// A payout to a bank account.
    Account,
}

impl CompensationType {
    /// Parses the wire value, or `None` when it is unknown.
    pub fn try_from_str(value: &str) -> Option<Self> {
        match value {
            "card" => Some(Self::Card),
            "account" => Some(Self::Account),
            _ => None,
        }
    }

    /// The wire value.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Account => "account",
        }
    }
}
