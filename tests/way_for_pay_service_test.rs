mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;
use wayforpay_laravel::domain::{Product, Transaction, TransactionInit};
use wayforpay_laravel::service::WayForPayService;

fn transaction() -> Transaction {
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "ORD1".into(),
        amount: 100.0,
        currency: "UAH".into(),
        order_date: 123456,
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Item", 100.0, 1).unwrap());
    transaction
}

#[laravel::test(app = common::create)]
async fn purchase_returns_html_form_that_auto_submits(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let html = service.purchase(&transaction(), None, None).unwrap();

    for needle in [
        "<!DOCTYPE html>",
        "<form id=\"wayforpay_form\"",
        "action=\"https://secure.wayforpay.com/pay\"",
        "method=\"POST\"",
        "name=\"merchantAccount\"",
        "value=\"test_merch_n1\"",
        "name=\"amount\"",
        "value=\"100\"",
        "name=\"currency\"",
        "value=\"UAH\"",
        "name=\"merchantSignature\"",
        "document.getElementById('wayforpay_form').submit()",
    ] {
        assert!(html.contains(needle), "missing {needle}");
    }
}

#[laravel::test(app = common::create)]
async fn get_purchase_form_data_returns_correct_form_data(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_purchase_form_data(
            &transaction(),
            Some("http://example.com/return"),
            Some("http://example.com/service"),
        )
        .unwrap();

    assert_eq!(form_data["merchantAccount"], "test_merch_n1");
    assert_eq!(form_data["merchantDomainName"], "www.market.ua");
    assert_eq!(form_data["amount"], 100.0);
    assert_eq!(form_data["currency"], "UAH");
    assert!(form_data.get("merchantSignature").is_some());
    assert_eq!(form_data["returnUrl"], "http://example.com/return");
    assert_eq!(form_data["serviceUrl"], "http://example.com/service");
}

#[laravel::test(app = common::create)]
async fn check_status_returns_correct_data(app: Application) {
    let _http = client::fake().with(
        "api.wayforpay.com/api",
        client::response().json(json!({"reasonCode": 1100, "transactionStatus": "Approved"})),
    );
    let service = app.resolve::<WayForPayService>().await;

    let response = service.check_status("ORD1").await.unwrap();

    assert_eq!(response["transactionStatus"], "Approved");
    assert_eq!(response["reasonCode"], 1100);
}

#[laravel::test(app = common::create)]
async fn refund_sends_correct_request(app: Application) {
    let _http = client::fake().with(
        "api.wayforpay.com/api",
        client::response().json(json!({"transactionStatus": "Refunded", "reasonCode": 1100})),
    );
    let service = app.resolve::<WayForPayService>().await;

    let response = service.refund("ORD1", 50.0, "UAH", "Return").await.unwrap();

    assert_eq!(response["transactionStatus"], "Refunded");
}
