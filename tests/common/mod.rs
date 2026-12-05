#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use wayforpay_laravel::WayForPayServiceProvider;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(WayForPayServiceProvider);
        })
        .with_envs([
            ("WAYFORPAY_MERCHANT_ACCOUNT", "test_merch_n1"),
            ("WAYFORPAY_MERCHANT_DOMAIN", "www.market.ua"),
            ("WAYFORPAY_SECRET_KEY", "flk3409refn54t54t*FNJRET"),
        ])
}

pub fn create() -> Application {
    configure().create()
}

pub fn fixture(path: &str) -> serde_json::Value {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path);
    let raw = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("cannot read {}: {e}", full.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", full.display()))
}
