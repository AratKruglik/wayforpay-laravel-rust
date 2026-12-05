/// Transaction status reported by WayForPay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransactionStatus {
    /// The payment went through.
    Approved,
    /// The payment was declined.
    Declined,
    /// The payment is being processed.
    InProcessing,
    /// The payment expired.
    Expired,
    /// The payment is pending.
    Pending,
    /// The payment was refunded.
    Refunded,
    /// The payment was voided.
    Voided,
    /// The payment waits for the amount to be confirmed (`WaitingAmountConfirm`).
    WaitingConfirm,
    /// The hold waits to be settled.
    WaitingAuthComplete,
    /// The acknowledgment status of a webhook (`accept`).
    Accept,
}

impl TransactionStatus {
    /// Parses the wire value, or `None` when it is unknown.
    pub fn try_from_str(value: &str) -> Option<Self> {
        match value {
            "Approved" => Some(Self::Approved),
            "Declined" => Some(Self::Declined),
            "InProcessing" => Some(Self::InProcessing),
            "Expired" => Some(Self::Expired),
            "Pending" => Some(Self::Pending),
            "Refunded" => Some(Self::Refunded),
            "Voided" => Some(Self::Voided),
            "WaitingAmountConfirm" => Some(Self::WaitingConfirm),
            "WaitingAuthComplete" => Some(Self::WaitingAuthComplete),
            "accept" => Some(Self::Accept),
            _ => None,
        }
    }

    /// The wire value.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Approved => "Approved",
            Self::Declined => "Declined",
            Self::InProcessing => "InProcessing",
            Self::Expired => "Expired",
            Self::Pending => "Pending",
            Self::Refunded => "Refunded",
            Self::Voided => "Voided",
            Self::WaitingConfirm => "WaitingAmountConfirm",
            Self::WaitingAuthComplete => "WaitingAuthComplete",
            Self::Accept => "accept",
        }
    }

    /// Whether the status can no longer change.
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Self::Approved | Self::Declined | Self::Expired | Self::Refunded | Self::Voided
        )
    }

    /// Whether the status counts as a success.
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Approved | Self::Refunded | Self::Accept)
    }

    /// Whether the status belongs to a hold.
    pub fn is_hold(&self) -> bool {
        matches!(self, Self::WaitingAuthComplete | Self::WaitingConfirm)
    }
}
