//! Helpers for unit tests of crate-private code, which integration tests cannot reach.

use laravel::testing::prelude::*;
use serde_json::Value;

pub(crate) fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

pub(crate) fn fixture(path: &str) -> Value {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(path);
    let raw = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("cannot read {}: {e}", full.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", full.display()))
}

pub(crate) fn transaction_from_fixture(spec: &Value) -> Result<crate::domain::Transaction, crate::Error> {
    use crate::domain::{Client, ClientInit, Product, Transaction, TransactionInit};

    let text = |key: &str| spec[key].as_str().map(str::to_string);
    let client = spec["client"]
        .as_object()
        .map(|c| {
            let field = |key: &str| c.get(key).and_then(Value::as_str).map(str::to_string);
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
