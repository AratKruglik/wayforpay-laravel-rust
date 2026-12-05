mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;
use wayforpay_laravel::domain::{Product, Transaction, TransactionInit};
use wayforpay_laravel::service::WayForPayService;

#[laravel::test(app = common::create)]
async fn create_invoice_sends_correct_request(app: Application) {
    let _http = client::fake().with(
        "api.wayforpay.com/api",
        client::response().json(json!({"invoiceUrl": "http://pay.com", "reasonCode": 1100})),
    );
    let service = app.resolve::<WayForPayService>().await;

    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "INV1".into(),
        amount: 100.0,
        currency: "UAH".into(),
        order_date: 123456,
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Item", 100.0, 1).unwrap());

    let response = service.create_invoice(&transaction, None, None).await.unwrap();

    assert_eq!(response["invoiceUrl"], "http://pay.com");
}

#[laravel::test(app = common::create)]
async fn remove_invoice_sends_correct_request(app: Application) {
    let _http = client::fake().with(
        "api.wayforpay.com/api",
        client::response().json(json!({"reason": "Removed", "reasonCode": 1100})),
    );
    let service = app.resolve::<WayForPayService>().await;

    let response = service.remove_invoice("INV1").await.unwrap();

    assert_eq!(response["reason"], "Removed");
}
