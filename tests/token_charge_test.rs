mod common;

use laravel::event;
use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::domain::{CardToken, Product, Transaction, TransactionInit};
use wayforpay_laravel::events::WayForPayCallbackReceived;
use wayforpay_laravel::service::WayForPayService;
use wayforpay_laravel::{Error, SignatureGenerator};

const TOKEN: &str = "550e8400-e29b-41d4-a716-446655440000";

fn transaction(order_reference: &str, hold_timeout: Option<i64>) -> Transaction {
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: order_reference.into(),
        amount: 100.0,
        currency: "UAH".into(),
        order_date: 1415379863,
        hold_timeout,
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Item", 100.0, 1).unwrap());
    transaction
}

fn make_token_sale_transaction() -> Transaction {
    transaction("ORD_TOKEN_SALE", None)
}

fn make_token_hold_transaction(hold_timeout: Option<i64>) -> Transaction {
    transaction("ORD_TOKEN_HOLD", hold_timeout)
}

fn fake(response: Value) -> HttpFake {
    client::fake().with("api.wayforpay.com/api", client::response().json(response))
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn app_with_default_hold_timeout() -> Application {
    common::configure().with_env("WAYFORPAY_HOLD_TIMEOUT", "86400").create()
}

#[laravel::test(app = common::create)]
async fn charge_with_token_sends_correct_request_without_card_fields(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;
    let token = CardToken::new(TOKEN).unwrap();

    let response = service
        .charge_with_token(&make_token_sale_transaction(), &token, None)
        .await
        .unwrap();

    assert_eq!(response["transactionStatus"], "Approved");
    http.assert_sent(|request| {
        let data = body(request);
        data["transactionType"] == "CHARGE"
            && data["merchantTransactionType"] == "SALE"
            && data["merchantTransactionSecureType"] == "AUTO"
            && data["apiVersion"] == 1
            && data["recToken"] == TOKEN
            && ["card", "expMonth", "expYear", "cardCvv", "cardHolder"]
                .iter()
                .all(|key| data.get(key).is_none())
            && data.get("merchantSignature").is_some()
    });
}

#[laravel::test(app = common::create)]
async fn charge_with_token_throws_when_transaction_carries_hold_timeout(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;
    let token = CardToken::new(TOKEN).unwrap();

    let err = service
        .charge_with_token(&make_token_hold_transaction(Some(604800)), &token, None)
        .await
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert_eq!(
        err.to_string(),
        "holdTimeout is only supported for hold (AUTH) operations. Use hold(), getHoldFormData() or holdCharge(). \
         For token-based holds use holdChargeWithToken()."
    );
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn hold_charge_with_token_sends_correct_request_with_auth_and_hold_timeout_from_transaction(app: Application) {
    let http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;
    let token = CardToken::new(TOKEN).unwrap();

    let response = service
        .hold_charge_with_token(&make_token_hold_transaction(Some(604800)), &token, None)
        .await
        .unwrap();

    assert_eq!(response["transactionStatus"], "WaitingAuthComplete");
    http.assert_sent(|request| {
        let data = body(request);
        data["transactionType"] == "CHARGE"
            && data["merchantTransactionType"] == "AUTH"
            && data["merchantTransactionSecureType"] == "AUTO"
            && data["holdTimeout"] == 604800
            && data["apiVersion"] == 1
            && data["recToken"] == TOKEN
            && data.get("card").is_none()
    });
}

#[laravel::test(app = app_with_default_hold_timeout)]
async fn hold_charge_with_token_falls_back_to_config_default_hold_timeout_when_transaction_has_none(app: Application) {
    let http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;
    let token = CardToken::new(TOKEN).unwrap();

    service
        .hold_charge_with_token(&make_token_hold_transaction(None), &token, None)
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["holdTimeout"] == 86400);
}

#[laravel::test(app = common::create)]
async fn charge_with_token_throws_way_for_pay_exception_on_decline(app: Application) {
    let _http = fake(json!({"reason": "Declined by issuer", "reasonCode": 1101}));
    let service = app.resolve::<WayForPayService>().await;
    let token = CardToken::new(TOKEN).unwrap();

    let err = service
        .charge_with_token(&make_token_sale_transaction(), &token, None)
        .await
        .unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }));
    assert_eq!(err.to_string(), "Declined by issuer");
}

#[laravel::test(app = common::create)]
async fn hold_charge_with_token_does_not_throw_on_pending_reason_code_5105(app: Application) {
    let _http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;
    let token = CardToken::new(TOKEN).unwrap();

    let response = service
        .hold_charge_with_token(&make_token_hold_transaction(Some(604800)), &token, None)
        .await
        .unwrap();

    assert_eq!(response["reasonCode"], 5105);
}

#[laravel::test(app = common::create)]
async fn card_token_rejects_empty_token_before_any_network_call() {
    let http = client::fake();

    let err = CardToken::new("").unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert_eq!(err.to_string(), "Card token cannot be empty");
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn card_token_rejects_invalid_characters_before_any_network_call() {
    let http = client::fake();

    let err = CardToken::new("invalid token!").unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert_eq!(err.to_string(), "Card token contains invalid characters");
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn webhook_payload_carrying_rec_token_reaches_way_for_pay_callback_received_unchanged(app: Application) {
    let events = event::fake();
    let service = app.resolve::<WayForPayService>().await;
    let mut data = json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD_TOKEN_WEBHOOK",
        "amount": "100.00",
        "currency": "UAH",
        "authCode": "123456",
        "cardPan": "4111****1111",
        "transactionStatus": "Approved",
        "reasonCode": "1100",
        "recToken": TOKEN,
    });
    let signature =
        SignatureGenerator::new("flk3409refn54t54t*FNJRET").generate_for_service_url(data.as_object().unwrap());
    data["merchantSignature"] = json!(signature);

    let response = service.handle_webhook(data).await.unwrap();

    assert_eq!(response["orderReference"], "ORD_TOKEN_WEBHOOK");
    events.assert_dispatched_where::<WayForPayCallbackReceived>(|event| event.data["recToken"] == TOKEN);
}
