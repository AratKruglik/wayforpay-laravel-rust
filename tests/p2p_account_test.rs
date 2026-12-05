mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::{AccountTransfer, AccountTransferInit};
use wayforpay_laravel::enums::ReasonCode;
use wayforpay_laravel::service::WayForPayService;

const IBAN: &str = "UA213223130000026007233566001";

fn fake(response: Value) -> HttpFake {
    client::fake().with("api.wayforpay.com/api", client::response().json(response))
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn transfer(order_reference: &str, amount: f64) -> AccountTransfer {
    AccountTransfer::new(AccountTransferInit {
        order_reference: order_reference.into(),
        amount,
        currency: "UAH".into(),
        iban: IBAN.into(),
        okpo: "12345678".into(),
        account_name: "Test Receiver".into(),
        ..Default::default()
    })
    .unwrap()
}

#[laravel::test(app = common::create)]
async fn p2p_account_sends_correct_request(app: Application) {
    let http = fake(json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD_P2P_001",
        "transactionStatus": "Approved",
        "reasonCode": 1100,
        "amount": 1500.0,
        "currency": "UAH",
    }));
    let service = app.resolve::<WayForPayService>().await;

    let response = service.p2p_account(&transfer("ORD_P2P_001", 1500.0)).await.unwrap();

    assert_eq!(response["transactionStatus"], "Approved");
    assert_eq!(response["reasonCode"], 1100);
    http.assert_sent(|request| {
        let data = body(request);
        data["transactionType"] == "P2P_ACCOUNT"
            && data["merchantAccount"] == "test_merch_n1"
            && data["apiVersion"] == 1
            && data["orderReference"] == "ORD_P2P_001"
            && data["amount"].as_f64() == Some(1500.0)
            && data["currency"] == "UAH"
            && data["iban"] == IBAN
            && data["okpo"] == "12345678"
            && data["accountName"] == "Test Receiver"
            && data.get("merchantSignature").is_some()
    });
}

#[laravel::test(app = common::create)]
async fn p2p_account_sends_optional_fields(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;
    let transfer = AccountTransfer::new(AccountTransferInit {
        order_reference: "ORD_P2P_002".into(),
        amount: 2000.0,
        currency: "UAH".into(),
        iban: IBAN.into(),
        okpo: "12345678".into(),
        account_name: "Test Receiver".into(),
        description: Some("Payment for services".into()),
        service_url: Some("https://callback.com/webhook".into()),
        recipient_last_name: Some("Doe".into()),
        recipient_phone: Some("+380501234567".into()),
        recipient_email: Some("recipient@example.com".into()),
    })
    .unwrap();

    service.p2p_account(&transfer).await.unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        data["description"] == "Payment for services"
            && data["serviceUrl"] == "https://callback.com/webhook"
            && data["recipientLastName"] == "Doe"
            && data["recipientPhone"] == "+380501234567"
            && data["recipientEmail"] == "recipient@example.com"
    });
}

#[laravel::test(app = common::create)]
async fn p2p_account_throws_exception_on_error_response(app: Application) {
    let _http = fake(json!({"reason": "Duplicate order reference", "reasonCode": 1118}));
    let service = app.resolve::<WayForPayService>().await;

    let err = service.p2p_account(&transfer("ORD_P2P_DUP", 1000.0)).await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }));
    assert_eq!(err.to_string(), "Duplicate order reference");
    assert_eq!(err.reason_code(), Some(ReasonCode::DuplicateOrderReference));
}
