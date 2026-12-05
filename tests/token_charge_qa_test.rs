mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::domain::{CardToken, Client, ClientInit, Product, Transaction, TransactionInit};
use wayforpay_laravel::service::WayForPayService;

const TOKEN: &str = "550e8400-e29b-41d4-a716-446655440000";

fn qa_token_sale_transaction(client: Option<Client>) -> Transaction {
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "ORD_QA_TOKEN_SALE".into(),
        amount: 100.0,
        currency: "UAH".into(),
        order_date: 1415379863,
        client,
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Item", 100.0, 1).unwrap());
    transaction
}

fn qa_token_hold_transaction(hold_timeout: Option<i64>) -> Transaction {
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "ORD_QA_TOKEN_HOLD".into(),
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

fn fake(response: Value) -> HttpFake {
    client::fake().with("api.wayforpay.com/api", client::response().json(response))
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn token() -> CardToken {
    CardToken::new(TOKEN).unwrap()
}

#[laravel::test(app = common::create)]
async fn charge_with_token_includes_service_url_in_payload_when_provided(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .charge_with_token(
            &qa_token_sale_transaction(None),
            &token(),
            Some("https://example.com/callback"),
        )
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["serviceUrl"] == "https://example.com/callback");
}

#[laravel::test(app = common::create)]
async fn hold_charge_with_token_includes_service_url_in_payload_when_provided(app: Application) {
    let http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .hold_charge_with_token(
            &qa_token_hold_transaction(Some(604800)),
            &token(),
            Some("https://example.com/hold-callback"),
        )
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["serviceUrl"] == "https://example.com/hold-callback");
}

#[laravel::test(app = common::create)]
async fn charge_with_token_service_url_is_merged_after_signing_and_does_not_change_merchant_signature(
    app: Application,
) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .charge_with_token(&qa_token_sale_transaction(None), &token(), None)
        .await
        .unwrap();
    service
        .charge_with_token(
            &qa_token_sale_transaction(None),
            &token(),
            Some("https://example.com/callback"),
        )
        .await
        .unwrap();

    http.assert_sent_count(2);
    let signatures = http
        .sent()
        .iter()
        .map(|request| body(request)["merchantSignature"].clone())
        .collect::<Vec<_>>();
    assert_eq!(signatures[0], signatures[1]);
}

#[laravel::test(app = common::create)]
async fn charge_with_token_omits_client_ip_address_and_client_fields_entirely_when_no_client_is_passed(
    app: Application,
) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .charge_with_token(&qa_token_sale_transaction(None), &token(), None)
        .await
        .unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        ["clientIpAddress", "clientEmail", "clientPhone"]
            .iter()
            .all(|key| data.get(key).is_none())
    });
}

#[laravel::test(app = common::create)]
async fn charge_with_token_merges_client_fields_and_defaults_client_ip_address_to_127_0_0_1_without_an_http_request_context(
    app: Application,
) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;
    let client = Client::new(ClientInit {
        name_first: Some("John".into()),
        name_last: Some("Doe".into()),
        email: Some("john@example.com".into()),
        phone: Some("+380671234567".into()),
        ..Default::default()
    })
    .unwrap();

    service
        .charge_with_token(&qa_token_sale_transaction(Some(client)), &token(), None)
        .await
        .unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        data["clientEmail"] == "john@example.com" && data["clientIpAddress"] == "127.0.0.1"
    });
}

#[test]
fn card_token_accepts_a_token_exactly_at_the_255_character_max_length_boundary() {
    let token = CardToken::new("a".repeat(255)).unwrap();

    assert_eq!(token.rec_token().len(), 255);
    assert_eq!(token.to_value(), json!({"recToken": "a".repeat(255)}));
}

#[test]
fn card_token_debug_info_never_contains_the_raw_token_for_a_long_token() {
    let token = CardToken::new(TOKEN).unwrap();

    assert!(!format!("{token:?}").contains(TOKEN));
}

#[test]
fn card_token_debug_info_at_the_11_character_boundary_partially_masks_without_leaking_the_raw_token() {
    let token = CardToken::new("abcdefghijk").unwrap();
    let debug = format!("{token:?}");

    assert!(debug.contains(r#""abcdef*hijk""#), "{debug}");
    assert!(!debug.contains(r#""abcdefghijk""#), "{debug}");
}

#[test]
fn card_token_debug_info_at_the_10_character_boundary_fully_masks() {
    let token = CardToken::new("abcdefghij").unwrap();

    assert!(format!("{token:?}").contains(&format!("\"{}\"", "*".repeat(10))));
}

#[laravel::test(app = common::create)]
async fn hold_charge_with_token_does_not_throw_on_pending_reason_code_1131(app: Application) {
    let _http = fake(json!({"transactionStatus": "InProcessing", "reasonCode": 1131}));
    let service = app.resolve::<WayForPayService>().await;

    let response = service
        .hold_charge_with_token(&qa_token_hold_transaction(Some(604800)), &token(), None)
        .await
        .unwrap();

    assert_eq!(response["reasonCode"], 1131);
}

#[laravel::test(app = common::create)]
async fn hold_charge_with_token_does_not_throw_on_pending_reason_code_5100(app: Application) {
    let _http = fake(json!({"transactionStatus": "InProcessing", "reasonCode": 5100}));
    let service = app.resolve::<WayForPayService>().await;

    let response = service
        .hold_charge_with_token(&qa_token_hold_transaction(Some(604800)), &token(), None)
        .await
        .unwrap();

    assert_eq!(response["reasonCode"], 5100);
}

#[laravel::test(app = common::create)]
async fn hold_charge_with_token_does_not_throw_invalid_argument_exception_when_transaction_carries_hold_timeout(
    app: Application,
) {
    let _http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;

    let response = service
        .hold_charge_with_token(&qa_token_hold_transaction(Some(604800)), &token(), None)
        .await
        .unwrap();

    assert_eq!(response["reasonCode"], 5105);
}
