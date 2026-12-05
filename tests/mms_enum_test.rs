use wayforpay_laravel::enums::{CompensationType, PartnerStatus};

#[test]
fn partner_status_enum_has_correct_values() {
    assert_eq!(PartnerStatus::New.as_str(), "New");
    assert_eq!(PartnerStatus::Active.as_str(), "Active");
    assert_eq!(PartnerStatus::Blocked.as_str(), "Blocked");
}

#[test]
fn partner_status_can_be_created_from_string() {
    assert_eq!(PartnerStatus::try_from_str("New"), Some(PartnerStatus::New));
    assert_eq!(PartnerStatus::try_from_str("Active"), Some(PartnerStatus::Active));
    assert_eq!(PartnerStatus::try_from_str("Blocked"), Some(PartnerStatus::Blocked));
}

#[test]
fn partner_status_try_from_returns_null_for_unknown_value() {
    assert_eq!(PartnerStatus::try_from_str("Unknown"), None);
}

#[test]
fn compensation_type_enum_has_correct_values() {
    assert_eq!(CompensationType::Card.as_str(), "card");
    assert_eq!(CompensationType::Account.as_str(), "account");
}

#[test]
fn compensation_type_can_be_created_from_string() {
    assert_eq!(CompensationType::try_from_str("card"), Some(CompensationType::Card));
    assert_eq!(
        CompensationType::try_from_str("account"),
        Some(CompensationType::Account)
    );
}

#[test]
fn compensation_type_try_from_returns_null_for_unknown_value() {
    assert_eq!(CompensationType::try_from_str("crypto"), None);
}
