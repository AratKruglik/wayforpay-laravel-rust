mod common;

use hmac::{Hmac, KeyInit, Mac};
use laravel::axum::body::Body;
use laravel::http::Request;
use laravel::testing::prelude::*;
use md5::Md5;
use serde_json::{Map, Value, json};
use wayforpay_laravel::service::WayForPayService;
use wayforpay_laravel::{Error, SignatureGenerator};

const SECRET: &str = "flk3409refn54t54t*FNJRET";

fn build_webhook_payload(order_reference: &str) -> Value {
    let mut data = json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": order_reference,
        "amount": 1.5,
        "currency": "UAH",
        "authCode": "123456",
        "cardPan": "4111****1111",
        "transactionStatus": "Approved",
        "reasonCode": "1100",
    });
    let signature = SignatureGenerator::new(SECRET).generate_for_service_url(data.as_object().unwrap());
    data["merchantSignature"] = json!(signature);
    data
}

async fn request_with_content_type(content_type: &str, body: String) -> Request {
    let mut request = Request::from_http(
        laravel::axum::http::Request::builder()
            .method("POST")
            .uri("/wayforpay/webhook")
            .header("content-type", content_type)
            .body(Body::from(body))
            .unwrap(),
    );
    request.load_input().await.unwrap();
    request
}

fn without_time_and_signature(mut response: Value) -> Value {
    let body = response.as_object_mut().unwrap();
    body.remove("time");
    body.remove("signature");
    response
}

fn assert_signed_accept(payload: &Value, order_reference: &str) {
    assert_eq!(payload["orderReference"], order_reference);
    assert_eq!(payload["status"], "accept");
    assert_eq!(
        payload["signature"],
        SignatureGenerator::new(SECRET).generate_response_signature(
            payload["orderReference"].as_str().unwrap(),
            "accept",
            payload["time"].as_i64().unwrap()
        )
    );
}

#[laravel::test(app = common::create)]
async fn get_verify_form_data_contains_return_url_service_url_amount_0_and_payment_system_lookup_card(
    app: Application,
) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_verify_form_data(
            "ORD_VERIFY_1",
            "https://shop.example.com/return",
            Some("https://shop.example.com/service"),
            None,
        )
        .unwrap();

    assert_eq!(form_data["returnUrl"], "https://shop.example.com/return");
    assert_eq!(form_data["serviceUrl"], "https://shop.example.com/service");
    assert_eq!(form_data["amount"], 0);
    assert_eq!(form_data["paymentSystem"], "lookupCard");
    assert!(form_data.get("merchantSignature").is_some());
}

#[laravel::test(app = common::create)]
async fn get_verify_form_data_without_service_url_omits_the_key(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_verify_form_data("ORD_VERIFY_NO_SERVICE", "https://shop.example.com/return", None, None)
        .unwrap();

    assert!(form_data.get("serviceUrl").is_none());
}

#[laravel::test(app = common::create)]
async fn get_verify_form_data_merchant_signature_is_unaffected_by_return_url_and_service_url(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_verify_form_data(
            "ORD_VERIFY_SIG",
            "https://shop.example.com/return",
            Some("https://shop.example.com/service"),
            None,
        )
        .unwrap();

    let mut mac = Hmac::<Md5>::new_from_slice(b"flk3409refn54t54t*FNJRET").unwrap();
    mac.update(b"test_merch_n1;www.market.ua;ORD_VERIFY_SIG;0;UAH");
    let expected: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();

    assert_eq!(form_data["merchantSignature"], expected);
}

#[laravel::test(app = common::create)]
async fn verify_renders_html_form_posting_to_the_verify_endpoint_not_pay(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let html = service
        .verify("ORD_VERIFY_HTML", "https://shop.example.com/return", None, None)
        .unwrap();

    assert!(html.contains("action=\"https://secure.wayforpay.com/verify\""));
    assert!(!html.contains("action=\"https://secure.wayforpay.com/pay\""));
    assert!(html.contains("name=\"paymentSystem\""));
    assert!(html.contains("value=\"lookupCard\""));
}

#[laravel::test(app = common::create)]
#[allow(deprecated)]
async fn verify_card_throws_logic_exception_pointing_to_the_replacement_api(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service.verify_card("ORD_LEGACY", None).unwrap_err();

    assert!(matches!(err, Error::Logic(_)));
    assert!(err.to_string().contains("getVerifyFormData"));
    assert!(err.to_string().contains("verify"));
    assert_eq!(
        err.to_string(),
        "verifyCard() cannot work: POST /verify is a browser form endpoint and returns no \"url\". \
         Use getVerifyFormData($orderReference, $returnUrl, $serviceUrl) and submit it as an HTML form."
    );
}

/// PHP builds this request with the mangled JSON as a `$_POST` key; a Rust request cannot carry input that its body does
/// not hold, so the mangled variant is the same JSON sent as `text/plain`, which leaves the input empty in the same way.
#[laravel::test(app = common::create)]
async fn handle_webhook_request_decodes_a_json_body_that_arrived_mangled_as_a_form_field_name(app: Application) {
    let service = app.resolve::<WayForPayService>().await;
    let json = serde_json::to_string(&build_webhook_payload("ORD_MANGLED")).unwrap();

    let mangled_request = request_with_content_type("text/plain", json.clone()).await;
    let proper_request = request_with_content_type("application/json", json).await;

    assert!(
        !mangled_request
            .parse::<Map<String, Value>>()
            .unwrap()
            .contains_key("merchantAccount")
    );

    let from_mangled = service.handle_webhook_request(&mangled_request).await.unwrap();
    let from_proper = service.handle_webhook_request(&proper_request).await.unwrap();

    assert_signed_accept(&from_mangled, "ORD_MANGLED");
    assert_eq!(
        without_time_and_signature(from_mangled),
        without_time_and_signature(from_proper)
    );
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_controller_accepts_a_json_body_with_no_json_content_type_and_returns_the_signed_accept_response(
    app: Application,
) {
    let json = serde_json::to_string(&build_webhook_payload("ORD_CONTROLLER_MANGLED")).unwrap();

    let response = app
        .post(common::WEBHOOK_PATH)
        .header("content-type", "text/plain")
        .body(json)
        .await;

    response.assert_ok();
    assert_signed_accept(&response.json(), "ORD_CONTROLLER_MANGLED");
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_controller_returns_400_not_500_for_a_non_scalar_required_webhook_field(app: Application) {
    let json = json!({
        "merchantAccount": "x",
        "orderReference": "y",
        "transactionStatus": "z",
        "merchantSignature": ["a"],
    });

    let response = app
        .post(common::WEBHOOK_PATH)
        .header("content-type", "application/json")
        .body(json.to_string())
        .await;

    response
        .assert_bad_request()
        .assert_exact_json(json!({"status": "error", "message": "Missing required webhook field: merchantSignature"}));
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_controller_accepts_numeric_order_reference_and_transaction_status_with_a_valid_signature(
    app: Application,
) {
    let mut mac = Hmac::<Md5>::new_from_slice(SECRET.as_bytes()).unwrap();
    mac.update(b"test_merch_n1;12345;100.00;UAH;123456;4111****1111;1100;1100");
    let signature: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let json = json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": 12345,
        "amount": "100.00",
        "currency": "UAH",
        "authCode": "123456",
        "cardPan": "4111****1111",
        "transactionStatus": 1100,
        "reasonCode": "1100",
        "merchantSignature": signature,
    });

    let response = app
        .post(common::WEBHOOK_PATH)
        .header("content-type", "application/json")
        .body(json.to_string())
        .await;

    response.assert_ok();
    assert_signed_accept(&response.json(), "12345");
}
