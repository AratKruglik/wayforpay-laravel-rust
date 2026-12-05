use wayforpay_laravel::enums::ReasonCode;

#[test]
fn reason_code_enum_has_correct_values() {
    assert_eq!(ReasonCode::Ok as i64, 1100);
    assert_eq!(ReasonCode::DeclinedByIssuer as i64, 1101);
    assert_eq!(ReasonCode::RegularOk as i64, 4100);
}

#[test]
fn reason_code_enum_has_correct_success_checks() {
    assert!(ReasonCode::Ok.is_success());
    assert!(ReasonCode::RegularOk.is_success());
    assert!(!ReasonCode::BadCvv2.is_success());
}

#[test]
fn reason_code_enum_gives_correct_description() {
    assert_eq!(ReasonCode::Ok.description(), "Operation was performed without errors");
    assert_eq!(ReasonCode::BadCvv2.description(), "Wrong CVV code");
}

#[test]
fn reason_code_can_be_parsed_from_integer() {
    assert_eq!(ReasonCode::try_from_i64(1100), Some(ReasonCode::Ok));
    assert_eq!(ReasonCode::try_from_i64(9999), None);
}

#[test]
fn new_hold_related_reason_codes_are_pending_and_not_success() {
    for value in [1131, 5100, 5105] {
        let code = ReasonCode::try_from_i64(value).expect("known code");
        assert!(!code.description().is_empty());
        assert!(code.is_pending());
        assert!(!code.is_success());
    }
}

#[test]
fn regression_ok_reason_code_is_still_success_and_not_pending() {
    assert!(ReasonCode::Ok.is_success());
    assert!(!ReasonCode::Ok.is_pending());
}

#[test]
fn a_genuine_decline_is_neither_success_nor_pending() {
    assert!(!ReasonCode::DeclinedByIssuer.is_success());
    assert!(!ReasonCode::DeclinedByIssuer.is_pending());
}

#[test]
fn reason_code_values_and_descriptions_match_php() {
    let expected: [(i64, &str); 21] = [
        (1100, "Operation was performed without errors"),
        (1101, "Refusal of the issuing Bank"),
        (1102, "Wrong CVV code"),
        (1103, "The card is overdue"),
        (1104, "Lack of assets"),
        (1105, "Wrong card number or unallowable status"),
        (1106, "Limit of operations by card exceeded"),
        (1108, "Impossible to perform 3DS transaction"),
        (1109, "Format error"),
        (1114, "Transaction not allowed"),
        (1116, "System error"),
        (1118, "Duplicate order reference"),
        (1124, "Signature mismatch"),
        (1125, "Merchant account disabled"),
        (4100, "Regular operation successful"),
        (4101, "Subscription not found"),
        (4102, "Subscription already active"),
        (4103, "Subscription suspended"),
        (1131, "Transaction is in processing"),
        (5100, "Waiting for 3DS authentication data"),
        (5105, "Waiting for amount confirmation (hold)"),
    ];
    for (value, description) in expected {
        let code = ReasonCode::try_from_i64(value).unwrap_or_else(|| panic!("missing case {value}"));
        assert_eq!(code as i64, value);
        assert_eq!(code.description(), description);
    }
}
