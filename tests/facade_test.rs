mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::domain::{Card, Product, Transaction, TransactionInit};
use wayforpay_laravel::{Error, Mms, WayForPay, WayForPayMms};

fn transaction(order_reference: &str, hold_timeout: Option<i64>) -> Transaction {
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: order_reference.into(),
        amount: 10.0,
        currency: "UAH".into(),
        order_date: 1415379863,
        hold_timeout,
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Test Item", 10.0, 1).unwrap());
    transaction
}

fn fake(path: &str, response: Value) -> HttpFake {
    client::fake()
        .with(path, client::response().json(response))
        .prevent_stray_requests()
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

#[laravel::test(app = common::create)]
async fn facade_resolves_and_calls_service(app: Application) {
    let html = app
        .scope(async || WayForPay::purchase(&transaction("ORD_FACADE", None), None, None).await)
        .await
        .unwrap();

    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("<form id=\"wayforpay_form\""));
    assert!(html.contains("action=\"https://secure.wayforpay.com/pay\""));
    assert!(html.contains("name=\"merchantAccount\""));
    assert!(html.contains("value=\"test_merch_n1\""));
}

#[laravel::test(app = common::create)]
async fn facade_resolves_hold_and_returns_auto_submit_html(app: Application) {
    let html = app
        .scope(async || WayForPay::hold(&transaction("ORD_FACADE_HOLD", Some(604800)), None, None).await)
        .await
        .unwrap();

    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("name=\"merchantTransactionType\""));
    assert!(html.contains("value=\"AUTH\""));
}

#[laravel::test(app = common::create)]
async fn facade_resolves_get_hold_form_data(app: Application) {
    let form_data = app
        .scope(async || {
            WayForPay::get_hold_form_data(&transaction("ORD_FACADE_HOLD_FORM", Some(604800)), None, None).await
        })
        .await
        .unwrap();

    assert_eq!(form_data["merchantTransactionType"], "AUTH");
    assert_eq!(form_data["holdTimeout"], 604800);
}

#[laravel::test(app = common::create)]
async fn facade_resolves_hold_charge(app: Application) {
    let _http = fake(
        "api.wayforpay.com/api",
        json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}),
    );
    let card = Card::new("4111111111111111", "12", "25", "123", None).unwrap();

    let response = app
        .scope(async || WayForPay::hold_charge(&transaction("ORD_FACADE_HOLDCHARGE", Some(604800)), &card, None).await)
        .await
        .unwrap();

    assert_eq!(response["transactionStatus"], "WaitingAuthComplete");
}

#[laravel::test(app = common::create)]
async fn facade_resolves_cancel_hold(app: Application) {
    let http = fake(
        "api.wayforpay.com/api",
        json!({"transactionStatus": "Refunded", "reasonCode": 1100}),
    );

    let response = app
        .scope(async || WayForPay::cancel_hold("ORD_FACADE_CANCEL", 100.0, "UAH", None).await)
        .await
        .unwrap();

    assert_eq!(response["transactionStatus"], "Refunded");
    http.assert_sent(|request| body(request)["comment"] == "Hold cancelled");
}

#[laravel::test(app = common::create)]
async fn facade_cancel_hold_sends_the_given_comment(app: Application) {
    let http = fake(
        "api.wayforpay.com/api",
        json!({"transactionStatus": "Refunded", "reasonCode": 1100}),
    );

    app.scope(async || WayForPay::cancel_hold("ORD_FACADE_CANCEL", 100.0, "UAH", Some("Duplicate order")).await)
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["comment"] == "Duplicate order");
}

#[laravel::test(app = common::create)]
async fn facade_resolves_get_currency_rates(app: Application) {
    let _http = fake(
        "api.wayforpay.com/api",
        json!({
            "REASONCODE": 1100,
            "REASON": "Ok",
            "RATESDATE": 1519115604,
            "RATES": {"USD": 26.45},
        }),
    );

    let rates = app
        .scope(async || WayForPay::get_currency_rates(1519885604, None).await)
        .await
        .unwrap();

    assert_eq!(rates.rates_date(), 1519115604);
    assert_eq!(rates.rates()["USD"], json!(26.45));
    assert_eq!(rates.rates().len(), 1);
}

#[laravel::test(app = common::create)]
async fn facade_verify_defaults_the_currency_to_uah(app: Application) {
    let form_data = app
        .scope(async || {
            WayForPay::get_verify_form_data("ORD_FACADE_VERIFY", "https://example.com/back", None, None).await
        })
        .await
        .unwrap();

    assert_eq!(form_data["currency"], "UAH");
}

#[laravel::test(app = common::create)]
async fn facade_propagates_service_errors(app: Application) {
    let error = app
        .scope(async || WayForPay::get_verify_form_data("", "https://example.com/back", None, None).await)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::InvalidArgument(_)));
}

#[laravel::test(app = common::create)]
async fn mms_facade_and_alias_resolve_the_mms_service(app: Application) {
    let http = fake(
        "api.wayforpay.com/mms/*",
        json!({"reasonCode": 1100, "balance_UAH": 15000.50}),
    );

    let (direct, aliased) = app
        .scope(async || {
            (
                Mms::merchant_balance(None).await,
                WayForPayMms::merchant_balance(Some("05.04.2018")).await,
            )
        })
        .await;

    assert_eq!(direct.unwrap()["balance_UAH"], 15000.50);
    assert_eq!(aliased.unwrap()["reasonCode"], 1100);
    http.assert_sent(|request| {
        request.url().contains("merchantBalance.php") && body(request)["toDate"] == "05.04.2018"
    });
}
