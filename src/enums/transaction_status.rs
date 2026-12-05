/// Transaction status reported by WayForPay (PHP `TransactionStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransactionStatus {
    Approved,
    Declined,
    InProcessing,
    Expired,
    Pending,
    Refunded,
    Voided,
    WaitingConfirm,
    WaitingAuthComplete,
    Accept,
}

impl TransactionStatus {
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

    pub fn is_final(&self) -> bool {
        matches!(
            self,
            Self::Approved | Self::Declined | Self::Expired | Self::Refunded | Self::Voided
        )
    }

    pub fn is_success(&self) -> bool {
        matches!(self, Self::Approved | Self::Refunded | Self::Accept)
    }

    pub fn is_hold(&self) -> bool {
        matches!(self, Self::WaitingAuthComplete | Self::WaitingConfirm)
    }
}
