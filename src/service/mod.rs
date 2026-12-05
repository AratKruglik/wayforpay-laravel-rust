//! Port of `Services/WayForPayService.php`.

use std::sync::Arc;

use laravel::time::ExactDuration;

use crate::config::WayForPayConfig;
use crate::signature::SignatureGenerator;

#[expect(
    dead_code,
    reason = "the service methods that read these fields are ported in later tasks"
)]
pub struct WayForPayService {
    signature: Arc<SignatureGenerator>,
    merchant_account: String,
    merchant_domain: String,
    secret_key: String,
    timeout: ExactDuration,
    default_hold_timeout: Option<i64>,
}

impl WayForPayService {
    pub fn new(signature: Arc<SignatureGenerator>, config: &WayForPayConfig) -> Self {
        Self {
            signature,
            merchant_account: config.merchant_account.clone(),
            merchant_domain: config.merchant_domain.clone(),
            secret_key: config.secret_key.clone(),
            timeout: config.timeout,
            default_hold_timeout: config.default_hold_timeout,
        }
    }
}
