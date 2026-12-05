mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::{Card, Product, Transaction, TransactionInit};
use wayforpay_laravel::service::WayForPayService;

const HOLD_TIMEOUT_NOT_ALLOWED: &str =
    "holdTimeout is only supported for hold (AUTH) operations. Use hold(), getHoldFormData() or holdCharge().";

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

fn make_hold_transaction() -> Transaction {
    transaction("ORD_HOLD", Some(604800))
}

fn make_hold_transaction_with(hold_timeout: Option<i64>) -> Transaction {
    transaction("ORD_HOLD", hold_timeout)
}

fn card() -> Card {
    Card::new("4111111111111111", "12", "25", "123", None).unwrap()
}

fn fake(response: Value) -> HttpFake {
    client::fake().with("api.wayforpay.com/api", client::response().json(response))
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn make_sale_transaction() -> Transaction {
    transaction("ORD_SALE", None)
}

fn app_with_default_hold_timeout() -> Application {
    common::configure().with_env("WAYFORPAY_HOLD_TIMEOUT", "86400").create()
}

fn app_with_out_of_range_default_hold_timeout() -> Application {
    common::configure().with_env("WAYFORPAY_HOLD_TIMEOUT", "30").create()
}

#[laravel::test(app = common::create)]
async fn get_hold_form_data_contains_merchant_transaction_type_auth_and_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_hold_form_data(&make_hold_transaction(), None, None)
        .unwrap();

    assert_eq!(form_data["merchantTransactionType"], "AUTH");
    assert_eq!(form_data["holdTimeout"], 604800);
}

#[laravel::test(app = common::create)]
async fn hold_returns_html_containing_hidden_input_for_merchant_transaction_type_auth(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let html = service.hold(&make_hold_transaction(), None, None).unwrap();

    assert!(html.contains("name=\"merchantTransactionType\""));
    assert!(html.contains("value=\"AUTH\""));
}

#[laravel::test(app = common::create)]
async fn merchant_signature_from_get_hold_form_data_equals_merchant_signature_from_get_purchase_form_data_on_an_equivalent_non_hold_transaction(
    app: Application,
) {
    let service = app.resolve::<WayForPayService>().await;

    let hold_form_data = service
        .get_hold_form_data(&make_hold_transaction(), None, None)
        .unwrap();
    let purchase_form_data = service
        .get_purchase_form_data(&transaction("ORD_HOLD", None), None, None)
        .unwrap();

    assert_eq!(
        hold_form_data["merchantSignature"],
        purchase_form_data["merchantSignature"]
    );
    assert!(purchase_form_data.get("merchantTransactionType").is_none());
}

#[laravel::test(app = common::create)]
async fn hold_charge_sends_correct_request(app: Application) {
    let http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;
    let card = Card::new("4111111111111111", "12", "25", "123", Some("John Doe".into())).unwrap();

    let response = service
        .hold_charge(&make_hold_transaction(), &card, None)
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
            && data["card"] == "4111111111111111"
            && data["expMonth"] == "12"
            && data["expYear"] == "25"
            && data["cardCvv"] == "123"
            && data.get("merchantSignature").is_some()
    });
}

#[laravel::test(app = app_with_default_hold_timeout)]
async fn hold_charge_falls_back_to_config_default_hold_timeout_when_transaction_has_none(app: Application) {
    let http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .hold_charge(&make_hold_transaction_with(None), &card(), None)
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["holdTimeout"] == 86400);
}

#[laravel::test(app = app_with_default_hold_timeout)]
async fn hold_charge_transaction_hold_timeout_wins_over_config_default(app: Application) {
    let http = fake(json!({"transactionStatus": "WaitingAuthComplete", "reasonCode": 5105}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .hold_charge(&make_hold_transaction_with(Some(3600)), &card(), None)
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["holdTimeout"] == 3600);
}

#[laravel::test(app = app_with_out_of_range_default_hold_timeout)]
async fn out_of_range_config_default_hold_timeout_throws_invalid_argument_exception_at_call_time(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .hold_charge(&make_hold_transaction_with(None), &card(), None)
        .await
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains("Hold timeout must be between 60 and 1728000"));
}

#[laravel::test(app = app_with_default_hold_timeout)]
async fn config_default_hold_timeout_does_not_break_plain_purchase_charge_or_create_invoice(app: Application) {
    let _http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .get_purchase_form_data(&make_sale_transaction(), None, None)
        .unwrap();
    service.purchase(&make_sale_transaction(), None, None).unwrap();
    let charge = service.charge(&make_sale_transaction(), &card(), None).await;
    assert!(!matches!(charge, Err(Error::InvalidArgument(_))), "{charge:?}");
    let invoice = service.create_invoice(&make_sale_transaction(), None, None).await;
    assert!(!matches!(invoice, Err(Error::InvalidArgument(_))), "{invoice:?}");
}

#[laravel::test(app = common::create)]
async fn get_purchase_form_data_throws_when_transaction_carries_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .get_purchase_form_data(&make_hold_transaction(), None, None)
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains(HOLD_TIMEOUT_NOT_ALLOWED));
}

#[laravel::test(app = common::create)]
async fn purchase_throws_when_transaction_carries_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service.purchase(&make_hold_transaction(), None, None).unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains(HOLD_TIMEOUT_NOT_ALLOWED));
}

#[laravel::test(app = common::create)]
async fn charge_throws_when_transaction_carries_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .charge(&make_hold_transaction(), &card(), None)
        .await
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains(HOLD_TIMEOUT_NOT_ALLOWED));
}

#[laravel::test(app = common::create)]
async fn create_invoice_throws_when_transaction_carries_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .create_invoice(&make_hold_transaction(), None, None)
        .await
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains(HOLD_TIMEOUT_NOT_ALLOWED));
}

#[laravel::test(app = common::create)]
async fn regression_charge_without_hold_timeout_still_sends_merchant_transaction_type_sale_and_no_hold_timeout_key(
    app: Application,
) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service.charge(&make_sale_transaction(), &card(), None).await.unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        data["merchantTransactionType"] == "SALE" && data.get("holdTimeout").is_none()
    });
}

#[laravel::test(app = common::create)]
async fn regression_get_purchase_form_data_contains_no_merchant_transaction_type_key(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_purchase_form_data(&make_sale_transaction(), None, None)
        .unwrap();

    assert!(form_data.get("merchantTransactionType").is_none());
}

#[laravel::test(app = common::create)]
async fn settle_with_products_sends_product_name_product_price_and_product_count(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;
    let products = [
        Product::new("Item A", 30.0, 1).unwrap(),
        Product::new("Item B", 30.0, 1).unwrap(),
    ];

    service.settle("ORD_AUTH", 60.0, "UAH", Some(&products)).await.unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        let prices: Vec<_> = data["productPrice"]
            .as_array()
            .unwrap()
            .iter()
            .map(Value::as_f64)
            .collect();
        data["productName"] == json!(["Item A", "Item B"])
            && prices == [Some(30.0), Some(30.0)]
            && data["productCount"] == json!([1, 1])
    });
}

#[laravel::test(app = common::create)]
async fn settle_without_products_argument_does_not_send_product_keys_at_all(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service.settle("ORD_AUTH", 60.0, "UAH", None).await.unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        ["productName", "productPrice", "productCount"]
            .iter()
            .all(|key| data.get(key).is_none())
    });
}

#[laravel::test(app = common::create)]
async fn settle_with_empty_products_array_behaves_as_null(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service.settle("ORD_AUTH", 60.0, "UAH", Some(&[])).await.unwrap();

    http.assert_sent(|request| body(request).get("productName").is_none());
}

#[laravel::test(app = common::create)]
async fn settle_sends_partial_amount_exactly_as_given(app: Application) {
    let http = fake(json!({"transactionStatus": "Approved", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service.settle("ORD_AUTH", 60.0, "UAH", None).await.unwrap();

    http.assert_sent(|request| body(request)["amount"].as_f64() == Some(60.0));
}

#[laravel::test(app = common::create)]
async fn cancel_hold_sends_transaction_type_refund_with_default_comment(app: Application) {
    let http = fake(json!({"transactionStatus": "Refunded", "reasonCode": 1100}));
    let service = app.resolve::<WayForPayService>().await;

    service
        .cancel_hold("ORD_AUTH", 100.0, "UAH", "Hold cancelled")
        .await
        .unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        data["transactionType"] == "REFUND" && data["comment"] == "Hold cancelled"
    });
}

async fn assert_settle_does_not_throw(app: &Application, status: &str, code: i64) {
    let _http = fake(json!({"transactionStatus": status, "reasonCode": code}));
    let service = app.resolve::<WayForPayService>().await;

    let response = service.settle("ORD_AUTH", 60.0, "UAH", None).await.unwrap();

    assert_eq!(response["reasonCode"], code);
}

#[laravel::test(app = common::create)]
async fn fixture_driven_reason_code_5100_does_not_throw_from_parse_response(app: Application) {
    assert_settle_does_not_throw(&app, "WaitingAuthComplete", 5100).await;
}

#[laravel::test(app = common::create)]
async fn fixture_driven_reason_code_5105_does_not_throw_from_parse_response(app: Application) {
    assert_settle_does_not_throw(&app, "WaitingAuthComplete", 5105).await;
}

#[laravel::test(app = common::create)]
async fn fixture_driven_reason_code_1131_does_not_throw_from_parse_response(app: Application) {
    assert_settle_does_not_throw(&app, "InProcessing", 1131).await;
}

#[laravel::test(app = common::create)]
async fn fixture_driven_a_genuine_decline_1101_still_throws_way_for_pay_exception(app: Application) {
    let _http = fake(json!({"reason": "Declined by issuer", "reasonCode": 1101}));
    let service = app.resolve::<WayForPayService>().await;

    let err = service.settle("ORD_AUTH", 60.0, "UAH", None).await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }));
    assert_eq!(err.to_string(), "Declined by issuer");
}
