//! Middleware that the provider adds to the `web` and `api` groups.

mod client_ip;

pub use client_ip::{CaptureClientIp, current_client_ip};
