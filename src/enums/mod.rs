//! Enums ported from the PHP package's `Enums` namespace.

mod compensation_type;
mod partner_status;
mod reason_code;
mod transaction_status;

pub use compensation_type::CompensationType;
pub use partner_status::PartnerStatus;
pub use reason_code::ReasonCode;
pub use transaction_status::TransactionStatus;
