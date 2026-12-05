use serde_json::json;
use wayforpay_laravel::Error;
use wayforpay_laravel::enums::ReasonCode;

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
