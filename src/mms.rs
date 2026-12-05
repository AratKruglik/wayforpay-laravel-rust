//! Port of `Services/MmsService.php`.

use std::sync::Arc;

use laravel::time::ExactDuration;

use crate::config::WayForPayConfig;
use crate::signature::SignatureGenerator;

#[expect(
    dead_code,
    reason = "the service methods that read these fields are ported in a later task"
)]
pub struct MmsService {
    signature: Arc<SignatureGenerator>,
    merchant_account: String,
    timeout: ExactDuration,
}

impl MmsService {
    pub fn new(signature: Arc<SignatureGenerator>, config: &WayForPayConfig) -> Self {
        Self {
            signature,
            merchant_account: config.merchant_account.clone(),
            timeout: config.timeout,
        }
    }
}
