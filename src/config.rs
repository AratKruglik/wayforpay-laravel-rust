//! Package configuration read from the `WAYFORPAY_*` environment variables.

use std::fmt;

use laravel::config::Section;
use laravel::time::ExactDuration;

#[derive(Clone, Section)]
pub struct WayForPayConfig {
    #[env("WAYFORPAY_MERCHANT_ACCOUNT", default = "")]
    pub merchant_account: String,
    #[env("WAYFORPAY_SECRET_KEY", default = "")]
    pub secret_key: String,
    #[env("WAYFORPAY_MERCHANT_DOMAIN", default = "")]
    pub merchant_domain: String,
    #[env("WAYFORPAY_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
    #[env("WAYFORPAY_HOLD_TIMEOUT")]
    pub default_hold_timeout: Option<i64>,
    /// Exists for parity with PHP 3.2.0, which never reads it either.
    #[env("WAYFORPAY_DEBUG", default = false)]
    pub debug: bool,
}

impl fmt::Debug for WayForPayConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WayForPayConfig")
            .field("merchant_account", &self.merchant_account)
            .field("secret_key", &"***")
            .field("merchant_domain", &self.merchant_domain)
            .field("timeout", &self.timeout)
            .field("default_hold_timeout", &self.default_hold_timeout)
            .field("debug", &self.debug)
            .finish()
    }
}
