use wayforpay_laravel::enums::TransactionStatus;

#[test]
fn transaction_status_enum_has_correct_helpers() {
    assert!(TransactionStatus::Approved.is_success());
    assert!(!TransactionStatus::Declined.is_success());
    assert!(TransactionStatus::Approved.is_final());
    assert!(!TransactionStatus::Pending.is_final());
}

#[test]
fn transaction_status_can_be_parsed_from_string() {
    assert_eq!(
        TransactionStatus::try_from_str("Approved"),
        Some(TransactionStatus::Approved)
    );
}

#[test]
fn waiting_auth_complete_is_a_recognized_status_with_hold_semantics() {
    let status = TransactionStatus::try_from_str("WaitingAuthComplete").expect("known status");

    assert!(status.is_hold());
    assert!(!status.is_final());
    assert!(!status.is_success());
}

#[test]
fn waiting_amount_confirm_is_also_a_hold_status() {
    assert!(TransactionStatus::WaitingConfirm.is_hold());
}

#[test]
fn regression_approved_status_remains_final_and_successful() {
    assert!(TransactionStatus::Approved.is_final());
    assert!(TransactionStatus::Approved.is_success());
}

#[test]
fn non_hold_statuses_are_not_reported_as_hold() {
    assert!(!TransactionStatus::Declined.is_hold());
    assert!(!TransactionStatus::Approved.is_hold());
}

#[test]
fn transaction_status_values_and_flags_match_php() {
    use TransactionStatus::*;
    // (case, value, is_final, is_success, is_hold)
    let expected = [
        (Approved, "Approved", true, true, false),
        (Declined, "Declined", true, false, false),
        (InProcessing, "InProcessing", false, false, false),
        (Expired, "Expired", true, false, false),
        (Pending, "Pending", false, false, false),
        (Refunded, "Refunded", true, true, false),
        (Voided, "Voided", true, false, false),
        (WaitingConfirm, "WaitingAmountConfirm", false, false, true),
        (WaitingAuthComplete, "WaitingAuthComplete", false, false, true),
        (Accept, "accept", false, true, false),
    ];
    for (status, value, is_final, is_success, is_hold) in expected {
        assert_eq!(status.as_str(), value);
        assert_eq!(TransactionStatus::try_from_str(value), Some(status));
        assert_eq!(status.is_final(), is_final, "{value} is_final");
        assert_eq!(status.is_success(), is_success, "{value} is_success");
        assert_eq!(status.is_hold(), is_hold, "{value} is_hold");
    }
    assert_eq!(TransactionStatus::try_from_str("approved"), None);
}
