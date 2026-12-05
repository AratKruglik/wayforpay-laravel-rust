mod common;

use laravel::testing::prelude::*;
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
