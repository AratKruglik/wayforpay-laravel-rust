mod common;

use std::sync::Arc;

use laravel::http::client;
use serde_json::json;
use wayforpay_laravel::config::WayForPayConfig;
use wayforpay_laravel::enums::ReasonCode;
use wayforpay_laravel::service::WayForPayService;
use wayforpay_laravel::{Error, SignatureGenerator};

fn service() -> WayForPayService {
    let config = WayForPayConfig {
        merchant_account: "test_merch_n1".into(),
        secret_key: "secret".into(),
        merchant_domain: "www.market.ua".into(),
        timeout: std::time::Duration::from_secs(30).into(),
        default_hold_timeout: None,
        debug: false,
    };
    WayForPayService::new(Arc::new(SignatureGenerator::new("secret")), &config)
}

#[test]
fn signature_mismatch_default_message() {
    let error = Error::SignatureMismatch("Signature mismatch".into());

    assert_eq!(error.to_string(), "Signature mismatch");
}

#[test]
fn way_for_pay_exception_exposes_reason_code_and_response_data() {
    let response = json!({"reasonCode": 1101, "reason": "Declined by Bank"});
    let error = Error::WayForPay {
        message: "Declined by Bank".into(),
        reason_code: Some(ReasonCode::DeclinedByIssuer),
        response_data: response.clone(),
        source: None,
    };

    assert_eq!(error.to_string(), "Declined by Bank");
    assert!(error.is_wayforpay_exception());
    assert_eq!(error.reason_code(), Some(ReasonCode::DeclinedByIssuer));
    assert_eq!(error.response_data(), response);
}

#[test]
fn way_for_pay_exception_defaults_to_no_reason_code_and_empty_response_data() {
    let error = Error::WayForPay {
        message: "API request failed".into(),
        reason_code: None,
        response_data: json!({}),
        source: None,
    };

    assert_eq!(error.reason_code(), None);
    assert_eq!(error.response_data(), json!({}));
}

#[test]
fn signature_mismatch_is_a_way_for_pay_exception_without_reason_code() {
    let error = Error::SignatureMismatch("Invalid webhook signature".into());

    assert!(error.is_wayforpay_exception());
    assert_eq!(error.reason_code(), None);
    assert_eq!(error.response_data(), json!({}));
}

#[test]
fn argument_and_logic_errors_are_not_way_for_pay_exceptions() {
    let invalid = Error::InvalidArgument("bad".into());
    let logic = Error::Logic("bad".into());

    assert!(!invalid.is_wayforpay_exception());
    assert!(!logic.is_wayforpay_exception());
    assert_eq!(invalid.reason_code(), None);
    assert_eq!(logic.response_data(), json!({}));
}

#[test]
fn error_converts_into_laravel_error_and_keeps_its_type() {
    let error: laravel::Error = Error::SignatureMismatch("Signature mismatch".into()).into();

    assert!(error.is::<Error>());
    assert_eq!(error.to_string(), "Signature mismatch");
}

#[laravel::test(app = common::create)]
async fn service_throws_exception_on_api_failure_for_api_methods() {
    let _http = client::fake().with("*", client::response().status(500).body("Server Error".to_string()));

    let err = service().check_status("ORDER123").await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }));
    assert_eq!(err.to_string(), "API request failed");
}

#[laravel::test(app = common::create)]
async fn service_throws_exception_on_business_error_code_for_api_methods() {
    let _http = client::fake().with(
        "*",
        client::response().json(json!({"reasonCode": 1101, "reason": "Declined by Bank"})),
    );

    let err = service().check_status("ORDER123").await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }));
    assert_eq!(err.to_string(), "Declined by Bank");
    assert_eq!(err.reason_code(), Some(ReasonCode::DeclinedByIssuer));
}

#[laravel::test(app = common::create)]
async fn webhook_throws_exception_on_invalid_signature() {
    let data = json!({
        "merchantAccount": "test",
        "orderReference": "123",
        "transactionStatus": "Approved",
        "merchantSignature": "invalid_hash",
    });

    let err = service().handle_webhook(data).await.unwrap_err();

    assert!(matches!(err, Error::SignatureMismatch(_)));
    assert_eq!(err.to_string(), "Invalid webhook signature");
}
