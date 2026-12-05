/// WayForPay `reasonCode` values.
#[repr(i64)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReasonCode {
    /// Operation was performed without errors.
    Ok = 1100,
    /// Refusal of the issuing bank.
    DeclinedByIssuer = 1101,
    /// Wrong CVV code.
    BadCvv2 = 1102,
    /// The card is expired.
    ExpiredCard = 1103,
    /// Lack of funds.
    InsufficientFunds = 1104,
    /// Wrong card number or unallowable status.
    InvalidCard = 1105,
    /// Limit of operations by card exceeded.
    ExceedWithdrawalFrequency = 1106,
    /// Impossible to perform a 3DS transaction.
    ThreeDsFail = 1108,
    /// Format error.
    FormatError = 1109,
    /// Transaction not allowed.
    TransactionNotAllowed = 1114,
    /// System error.
    SystemError = 1116,
    /// Duplicate order reference.
    DuplicateOrderReference = 1118,
    /// The signature does not match.
    SignatureMismatch = 1124,
    /// The merchant is disabled.
    MerchantDisabled = 1125,
    /// A recurring payment operation succeeded.
    RegularOk = 4100,
    /// The recurring payment was not found.
    RegularNotFound = 4101,
    /// The recurring payment is already active.
    RegularAlreadyActive = 4102,
    /// The recurring payment is suspended.
    RegularSuspended = 4103,
    /// The transaction is being processed.
    TransactionInProcessing = 1131,
    /// Waiting for 3DS data.
    Wait3dsData = 5100,
    /// Waiting for the amount to be confirmed.
    WaitingAmountConfirm = 5105,
}

impl ReasonCode {
    /// Parses the numeric code, or `None` when it is unknown.
    pub fn try_from_i64(value: i64) -> Option<Self> {
        Some(match value {
            1100 => Self::Ok,
            1101 => Self::DeclinedByIssuer,
            1102 => Self::BadCvv2,
            1103 => Self::ExpiredCard,
            1104 => Self::InsufficientFunds,
            1105 => Self::InvalidCard,
            1106 => Self::ExceedWithdrawalFrequency,
            1108 => Self::ThreeDsFail,
            1109 => Self::FormatError,
            1114 => Self::TransactionNotAllowed,
            1116 => Self::SystemError,
            1118 => Self::DuplicateOrderReference,
            1124 => Self::SignatureMismatch,
            1125 => Self::MerchantDisabled,
            4100 => Self::RegularOk,
            4101 => Self::RegularNotFound,
            4102 => Self::RegularAlreadyActive,
            4103 => Self::RegularSuspended,
            1131 => Self::TransactionInProcessing,
            5100 => Self::Wait3dsData,
            5105 => Self::WaitingAmountConfirm,
            _ => return None,
        })
    }

    /// Whether the code reports success.
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Ok | Self::RegularOk)
    }

    /// Whether the operation is still being processed.
    pub fn is_pending(&self) -> bool {
        matches!(
            self,
            Self::TransactionInProcessing | Self::Wait3dsData | Self::WaitingAmountConfirm
        )
    }

    /// The description.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Ok => "Operation was performed without errors",
            Self::DeclinedByIssuer => "Refusal of the issuing Bank",
            Self::BadCvv2 => "Wrong CVV code",
            Self::ExpiredCard => "The card is overdue",
            Self::InsufficientFunds => "Lack of assets",
            Self::InvalidCard => "Wrong card number or unallowable status",
            Self::ExceedWithdrawalFrequency => "Limit of operations by card exceeded",
            Self::ThreeDsFail => "Impossible to perform 3DS transaction",
            Self::FormatError => "Format error",
            Self::TransactionNotAllowed => "Transaction not allowed",
            Self::SystemError => "System error",
            Self::DuplicateOrderReference => "Duplicate order reference",
            Self::SignatureMismatch => "Signature mismatch",
            Self::MerchantDisabled => "Merchant account disabled",
            Self::RegularOk => "Regular operation successful",
            Self::RegularNotFound => "Subscription not found",
            Self::RegularAlreadyActive => "Subscription already active",
            Self::RegularSuspended => "Subscription suspended",
            Self::TransactionInProcessing => "Transaction is in processing",
            Self::Wait3dsData => "Waiting for 3DS authentication data",
            Self::WaitingAmountConfirm => "Waiting for amount confirmation (hold)",
        }
    }
}
