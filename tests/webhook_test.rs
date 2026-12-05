mod common;

use laravel::event;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};
use wayforpay_laravel::events::WayForPayCallbackReceived;
use wayforpay_laravel::service::WayForPayService;
use wayforpay_laravel::{Error, SignatureGenerator};

const SECRET: &str = "flk3409refn54t54t*FNJRET";

fn signed(mut data: Map<String, Value>) -> Value {
    let signature = SignatureGenerator::new(SECRET).generate_for_service_url(&data);
    data.insert("merchantSignature".into(), json!(signature));
    Value::Object(data)
}

fn create_valid_webhook_data() -> Value {
    signed(
        json!({
            "merchantAccount": "test_merch_n1",
            "orderReference": "ORD123",
            "amount": "100.00",
            "currency": "UAH",
            "authCode": "123456",
            "cardPan": "4111****1111",
            "transactionStatus": "Approved",
            "reasonCode": "1100",
        })
        .as_object()
        .unwrap()
        .clone(),
    )
}

fn empty_secret_app() -> Application {
    common::configure()
        .with_envs([("WAYFORPAY_SECRET_KEY", "")])
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post(
                    "/wayforpay/callback",
                    wayforpay_laravel::http::handlers::webhook::handle,
                );
            });
        })
        .create()
}

fn signed_with_empty_key() -> Value {
    let mut data = json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD123",
        "amount": "100.00",
        "currency": "UAH",
        "authCode": "123456",
        "cardPan": "4111****1111",
        "transactionStatus": "Approved",
        "reasonCode": "1100",
    })
    .as_object()
    .unwrap()
    .clone();
    let signature = SignatureGenerator::new("").generate_for_service_url(&data);
    data.insert("merchantSignature".into(), json!(signature));
    Value::Object(data)
}

async fn assert_missing_field(app: &Application, data: Value, field: &str) {
    let service = app.resolve::<WayForPayService>().await;
    let err = service.handle_webhook(data).await.unwrap_err();
    assert!(matches!(err, Error::WayForPay { .. }), "{err:?}");
    assert_eq!(err.to_string(), format!("Missing required webhook field: {field}"));
}

#[laravel::test(app = common::create)]
async fn webhook_processes_valid_signature_and_dispatches_event(app: Application) {
    let events = event::fake();
    let service = app.resolve::<WayForPayService>().await;

    let response = service.handle_webhook(create_valid_webhook_data()).await.unwrap();

    assert_eq!(response["orderReference"], "ORD123");
    assert_eq!(response["status"], "accept");
    assert!(response.get("time").is_some());
    assert!(response.get("signature").is_some());
    events.assert_dispatched_where::<WayForPayCallbackReceived>(|event| {
        event.data["orderReference"] == "ORD123" && event.data["transactionStatus"] == "Approved"
    });
}

#[laravel::test(app = common::create)]
async fn webhook_throws_signature_mismatch_exception_for_invalid_signature(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .handle_webhook(json!({
            "merchantAccount": "test_merch_n1",
            "orderReference": "ORD123",
            "amount": "100.00",
            "currency": "UAH",
            "transactionStatus": "Approved",
            "merchantSignature": "invalid_signature_here",
        }))
        .await
        .unwrap_err();

    assert!(matches!(err, Error::SignatureMismatch(_)));
    assert_eq!(err.to_string(), "Invalid webhook signature");
}

#[laravel::test(app = empty_secret_app)]
async fn webhook_with_empty_secret_rejects_payload_signed_with_empty_key(app: Application) {
    let events = event::fake();
    let service = app.resolve::<WayForPayService>().await;

    let err = service.handle_webhook(signed_with_empty_key()).await.unwrap_err();

    assert!(matches!(err, Error::SignatureMismatch(_)), "{err:?}");
    events.assert_not_dispatched::<WayForPayCallbackReceived>();
}

#[laravel::test(app = empty_secret_app)]
async fn webhook_with_empty_secret_returns_403(app: Application) {
    let events = event::fake();

    let response = app
        .post(common::WEBHOOK_PATH)
        .header("content-type", "application/json")
        .body(signed_with_empty_key().to_string())
        .await;

    response
        .assert_forbidden()
        .assert_exact_json(json!({"status": "error", "message": "Invalid signature"}));
    events.assert_not_dispatched::<WayForPayCallbackReceived>();
}

#[laravel::test(app = common::create)]
async fn webhook_throws_exception_for_missing_merchant_account(app: Application) {
    let data =
        json!({"orderReference": "ORD123", "transactionStatus": "Approved", "merchantSignature": "some_signature"});
    assert_missing_field(&app, data, "merchantAccount").await;
}

#[laravel::test(app = common::create)]
async fn webhook_throws_exception_for_missing_order_reference(app: Application) {
    let data = json!({"merchantAccount": "test_merch_n1", "transactionStatus": "Approved", "merchantSignature": "some_signature"});
    assert_missing_field(&app, data, "orderReference").await;
}

#[laravel::test(app = common::create)]
async fn webhook_throws_exception_for_missing_transaction_status(app: Application) {
    let data =
        json!({"merchantAccount": "test_merch_n1", "orderReference": "ORD123", "merchantSignature": "some_signature"});
    assert_missing_field(&app, data, "transactionStatus").await;
}

#[laravel::test(app = common::create)]
async fn webhook_throws_exception_for_missing_merchant_signature(app: Application) {
    let data = json!({"merchantAccount": "test_merch_n1", "orderReference": "ORD123", "transactionStatus": "Approved"});
    assert_missing_field(&app, data, "merchantSignature").await;
}

#[laravel::test(app = common::create)]
async fn webhook_throws_exception_for_empty_required_field(app: Application) {
    let data = json!({
        "merchantAccount": "",
        "orderReference": "ORD123",
        "transactionStatus": "Approved",
        "merchantSignature": "some_signature",
    });
    assert_missing_field(&app, data, "merchantAccount").await;
}

#[laravel::test(app = common::create)]
async fn webhook_response_contains_valid_signature(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let response = service.handle_webhook(create_valid_webhook_data()).await.unwrap();

    let expected = SignatureGenerator::new(SECRET).generate_response_signature(
        response["orderReference"].as_str().unwrap(),
        response["status"].as_str().unwrap(),
        response["time"].as_i64().unwrap(),
    );
    assert_eq!(response["signature"], expected);
}

#[laravel::test(app = common::create)]
async fn webhook_accepts_waiting_auth_complete_status_and_dispatches_event_carrying_it(app: Application) {
    let events = event::fake();
    let service = app.resolve::<WayForPayService>().await;
    let data = signed(
        json!({
            "merchantAccount": "test_merch_n1",
            "orderReference": "ORD_HOLD",
            "amount": "100.00",
            "currency": "UAH",
            "authCode": "123456",
            "cardPan": "4111****1111",
            "transactionStatus": "WaitingAuthComplete",
            "reasonCode": "5105",
        })
        .as_object()
        .unwrap()
        .clone(),
    );

    let response = service.handle_webhook(data).await.unwrap();

    assert_eq!(response["orderReference"], "ORD_HOLD");
    events.assert_dispatched_where::<WayForPayCallbackReceived>(|event| {
        event.data["transactionStatus"] == "WaitingAuthComplete"
    });
}

#[laravel::test(app = common::create)]
async fn webhook_handles_optional_fields_gracefully(app: Application) {
    let events = event::fake();
    let service = app.resolve::<WayForPayService>().await;
    let signature = SignatureGenerator::new(SECRET).generate_for_service_url(
        json!({
            "merchantAccount": "test_merch_n1",
            "orderReference": "ORD123",
            "amount": "",
            "currency": "",
            "authCode": "",
            "cardPan": "",
            "transactionStatus": "Approved",
            "reasonCode": "",
        })
        .as_object()
        .unwrap(),
    );
    let data = json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD123",
        "transactionStatus": "Approved",
        "merchantSignature": signature,
    });

    let response = service.handle_webhook(data).await.unwrap();

    assert_eq!(response["orderReference"], "ORD123");
    assert_eq!(response["status"], "accept");
    events.assert_dispatched::<WayForPayCallbackReceived>();
}

async fn post_fixture(app: &Application, name: &str) -> (Value, laravel::testing::TestResponse) {
    let fixture = common::fixture(&format!("webhook/{name}.json"));
    let response = app
        .post(common::WEBHOOK_PATH)
        .header("content-type", fixture["content_type"].as_str().unwrap())
        .body(fixture["raw_body"].as_str().unwrap().to_owned())
        .await;
    (fixture, response)
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_signature_accepts_int_float_and_string_amounts(app: Application) {
    for (name, amount) in [
        ("json_amount_int", json!(100)),
        ("json_amount_float", json!(100.5)),
        ("json_amount_string", json!("100.00")),
    ] {
        let events = event::fake();
        let (fixture, response) = post_fixture(&app, name).await;

        assert_eq!(fixture["event_data"]["amount"], amount, "{name}");
        response.assert_ok().assert_json_path("status", "accept");
        events.assert_dispatched_where::<WayForPayCallbackReceived>(|event| {
            event.data["amount"] == amount && event.data["amount"].is_number() == amount.is_number()
        });
    }
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_empty_body_returns_400(app: Application) {
    let events = event::fake();

    let (_, response) = post_fixture(&app, "empty_body").await;

    response
        .assert_bad_request()
        .assert_exact_json(json!({"status": "error", "message": "Missing required webhook field: merchantAccount"}));
    events.assert_not_dispatched::<WayForPayCallbackReceived>();
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_invalid_json_returns_400_with_the_missing_field_message(app: Application) {
    let (_, response) = post_fixture(&app, "invalid_json").await;

    response
        .assert_bad_request()
        .assert_exact_json(json!({"status": "error", "message": "Missing required webhook field: merchantAccount"}));
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_multipart_missing_field_returns_400(app: Application) {
    let (_, response) = post_fixture(&app, "multipart_missing_field").await;

    response
        .assert_bad_request()
        .assert_exact_json(json!({"status": "error", "message": "Missing required webhook field: transactionStatus"}));
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_multipart_body_is_accepted(app: Application) {
    let (_, response) = post_fixture(&app, "multipart").await;

    response.assert_ok().assert_json_path("orderReference", "ORD123");
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_bad_signature_returns_403(app: Application) {
    let (_, response) = post_fixture(&app, "json_bad_signature").await;

    response
        .assert_forbidden()
        .assert_exact_json(json!({"status": "error", "message": "Invalid signature"}));
}

#[laravel::test(app = common::webhook_app)]
async fn json_object_in_the_first_form_key_is_decoded_when_the_body_is_not_json(app: Application) {
    let events = event::fake();

    let (fixture, response) = post_fixture(&app, "form_urlencoded_json_key_with_equals").await;

    response.assert_ok().assert_json_path("orderReference", "ORD123");
    events.assert_dispatched_where::<WayForPayCallbackReceived>(|event| event.data == fixture["event_data"]);
}

#[laravel::test(app = common::webhook_app)]
async fn json_in_the_first_query_key_is_decoded_when_the_body_is_empty(app: Application) {
    let fixture = common::fixture("webhook/form_urlencoded_json_key_with_equals.json");
    let key = fixture["raw_body"].as_str().unwrap().trim_end_matches('=');
    let query: String = key
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();

    let response = app
        .post(format!("{}?{query}", common::WEBHOOK_PATH))
        .header("content-type", "text/plain")
        .body("")
        .await;

    response.assert_ok().assert_json_path("orderReference", "ORD123");
}

#[laravel::test(app = common::webhook_app)]
async fn query_parameters_complete_the_form_body_like_request_all(app: Application) {
    let fixture = common::fixture("webhook/form_urlencoded.json");
    let body = fixture["raw_body"]
        .as_str()
        .unwrap()
        .replace("&merchantAccount=test_merch_n1", "");
    let body = body.replace("merchantAccount=test_merch_n1&", "");
    let events = event::fake();

    let response = app
        .post(format!("{}?merchantAccount=test_merch_n1", common::WEBHOOK_PATH))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body)
        .await;

    response.assert_ok();
    events.assert_dispatched_where::<WayForPayCallbackReceived>(|event| {
        let keys: Vec<&String> = event.data.as_object().unwrap().keys().collect();
        keys.first().map(|k| k.as_str()) == Some("orderReference")
            && keys.last().map(|k| k.as_str()) == Some("merchantAccount")
    });
}
