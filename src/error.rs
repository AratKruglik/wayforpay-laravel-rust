use serde_json::{Value, json};

use crate::enums::ReasonCode;

/// Every failure the package raises.
///
/// `laravel::Error` already converts from any `std::error::Error`, so `?` turns this into a
/// `laravel::Error` without a dedicated `From` impl (which would overlap that blanket impl).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// PHP `InvalidArgumentException`.
    #[error("{0}")]
    InvalidArgument(String),
    /// PHP `LogicException`.
    #[error("{0}")]
    Logic(String),
    /// PHP `WayForPayException`. `source` is PHP's `getPrevious()`.
    #[error("{message}")]
    WayForPay {
        message: String,
        reason_code: Option<ReasonCode>,
        response_data: Value,
        source: Option<Box<dyn std::error::Error + Send + Sync>>,
    },
    /// PHP `SignatureMismatchException`, a subclass of `WayForPayException`.
    #[error("{0}")]
    SignatureMismatch(String),
    /// PHP `TypeError` from `parseResponse`, whose return type is `array|string`. See ADR 0015.
    #[error("{0}")]
    UnexpectedResponse(String),
    /// PHP `ErrorException`, which Laravel throws for a warning such as "Array to string conversion".
    #[error("{0}")]
    PhpWarning(String),
    /// Transport failures that Laravel raises as `ConnectionException` and friends.
    #[error(transparent)]
    Http(#[from] laravel::http::client::Error),
    /// A listener of `WayForPayCallbackReceived` failed; PHP lets the listener's exception propagate.
    #[error("{0}")]
    Dispatch(laravel::Error),
    /// A facade could not resolve its service from the container, e.g. the provider is not registered.
    #[error("{0}")]
    Container(laravel::Error),
}

impl Error {
    pub fn is_wayforpay_exception(&self) -> bool {
        matches!(self, Self::WayForPay { .. } | Self::SignatureMismatch(_))
    }

    pub fn reason_code(&self) -> Option<ReasonCode> {
        match self {
            Self::WayForPay { reason_code, .. } => *reason_code,
            _ => None,
        }
    }

    pub fn response_data(&self) -> Value {
        match self {
            Self::WayForPay { response_data, .. } => response_data.clone(),
            _ => json!({}),
        }
    }
}
