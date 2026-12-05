#![allow(dead_code)]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use wayforpay_laravel::domain::{Client, ClientInit, Product, Transaction, TransactionInit};
use wayforpay_laravel::{Error, WayForPayServiceProvider};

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

pub const WEBHOOK_PATH: &str = "/api/wayforpay/callback";

/// The webhook route as an application registers it, with the default middleware (`TrimStrings` and
/// `ConvertEmptyStringsToNull` included): the handler must still match the PHP fixtures, which were recorded with
/// those middleware disabled.
pub fn webhook_app() -> Application {
    configure()
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post(
                    "/wayforpay/callback",
                    wayforpay_laravel::http::handlers::webhook::handle,
                );
            });
        })
        .create()
}

pub fn fixture(path: &str) -> serde_json::Value {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path);
    let raw = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("cannot read {}: {e}", full.display()));
    // Some fixtures nest deeper than serde_json's default limit of 128, up to PHP's 512.
    let mut deserializer = serde_json::Deserializer::from_str(&raw);
    deserializer.disable_recursion_limit();
    serde::Deserialize::deserialize(&mut deserializer)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", full.display()))
}

pub fn transaction_from_fixture(spec: &serde_json::Value) -> Result<Transaction, Error> {
    let text = |key: &str| spec[key].as_str().map(str::to_string);
    let client = spec["client"]
        .as_object()
        .map(|c| {
            let field = |key: &str| c.get(key).and_then(serde_json::Value::as_str).map(str::to_string);
            Client::new(ClientInit {
                name_first: field("nameFirst"),
                name_last: field("nameLast"),
                email: field("email"),
                phone: field("phone"),
                address: field("address"),
                city: field("city"),
                country: field("country"),
            })
        })
        .transpose()?;
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: text("orderReference").unwrap(),
        amount: spec["amount"].as_f64().unwrap(),
        currency: text("currency").unwrap(),
        order_date: spec["orderDate"].as_i64().unwrap(),
        client,
        payment_systems: text("paymentSystems"),
        default_payment_system: text("defaultPaymentSystem"),
        order_timeout: spec["orderTimeout"].as_i64(),
        order_lifetime: spec["orderLifetime"].as_i64(),
        regular_mode: text("regularMode"),
        regular_on: text("regularOn"),
        date_next: text("dateNext"),
        date_end: text("dateEnd"),
        regular_count: spec["regularCount"].as_i64(),
        regular_amount: spec["regularAmount"].as_f64(),
        hold_timeout: spec["holdTimeout"].as_i64(),
    })?;
    for product in spec["products"].as_array().unwrap() {
        transaction.add_product(Product::new(
            product["name"].as_str().unwrap(),
            product["price"].as_f64().unwrap(),
            product["count"].as_i64().unwrap(),
        )?);
    }
    Ok(transaction)
}
