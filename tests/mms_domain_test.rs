use serde_json::json;
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::{
    AccountTransfer, AccountTransferInit, CompensationAccount, CompensationCard, CompensationCardInit, Merchant,
    MerchantInit, Partner, PartnerInit,
};

const IBAN: &str = "UA213223130000026007233566001";

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) {
    match result {
        Err(error @ Error::InvalidArgument(_)) => assert_eq!(error.to_string(), message),
        other => panic!("expected InvalidArgument({message:?}), got {other:?}"),
    }
}

fn card_only(number: &str) -> Result<CompensationCard, Error> {
    CompensationCard::new(CompensationCardInit {
        card_number: number.into(),
        ..Default::default()
    })
}

fn account(iban: &str, okpo: &str, name: &str, mfo: Option<&str>) -> Result<CompensationAccount, Error> {
    CompensationAccount::new(iban, okpo, name, mfo.map(String::from))
}

fn partner(code: &str, site: &str, phone: &str, email: &str) -> Result<Partner, Error> {
    Partner::new(PartnerInit {
        partner_code: code.into(),
        site: site.into(),
        phone: phone.into(),
        email: email.into(),
        ..Default::default()
    })
}

fn merchant(site: &str, phone: &str, email: &str) -> Result<Merchant, Error> {
    Merchant::new(MerchantInit {
        site: site.into(),
        phone: phone.into(),
        email: email.into(),
        ..Default::default()
    })
}

fn transfer(init: AccountTransferInit) -> Result<AccountTransfer, Error> {
    AccountTransfer::new(init)
}

fn base_transfer() -> AccountTransferInit {
    AccountTransferInit {
        order_reference: "ORD1".into(),
        amount: 1000.0,
        currency: "UAH".into(),
        iban: IBAN.into(),
        okpo: "12345678".into(),
        account_name: "Receiver".into(),
        ..Default::default()
    }
}

// CompensationCard tests

#[test]
fn compensation_card_creates_correctly_with_valid_data() {
    let card = CompensationCard::new(CompensationCardInit {
        card_number: "4111111111111111".into(),
        exp_month: Some("12".into()),
        exp_year: Some("25".into()),
        cvv: Some("123".into()),
        holder_name: Some("John Doe".into()),
    })
    .unwrap();
    assert_eq!(card.card_number(), "4111111111111111");
    assert_eq!(card.exp_month(), Some("12"));
    assert_eq!(card.exp_year(), Some("25"));
    assert_eq!(card.cvv(), Some("123"));
    assert_eq!(card.holder_name(), Some("John Doe"));
}

#[test]
fn compensation_card_creates_with_only_card_number() {
    let card = card_only("4111111111111111").unwrap();
    assert_eq!(card.exp_month(), None);
    assert_eq!(card.exp_year(), None);
    assert_eq!(card.cvv(), None);
    assert_eq!(card.holder_name(), None);
}

#[test]
fn compensation_card_to_array_uses_compensation_card_prefix() {
    let card = CompensationCard::new(CompensationCardInit {
        card_number: "4111111111111111".into(),
        exp_month: Some("12".into()),
        exp_year: Some("25".into()),
        cvv: Some("123".into()),
        holder_name: Some("John Doe".into()),
    })
    .unwrap();
    let array = card.to_array();
    assert_eq!(
        array,
        json!({
            "compensationCardNumber": "4111111111111111",
            "compensationCardExpMonth": "12",
            "compensationCardExpYear": "25",
            "compensationCardCvv": "123",
            "compensationCardHolder": "John Doe",
        })
    );
    let keys: Vec<&String> = array.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "compensationCardNumber",
            "compensationCardExpMonth",
            "compensationCardExpYear",
            "compensationCardCvv",
            "compensationCardHolder"
        ]
    );
}

#[test]
fn compensation_card_to_array_omits_null_fields() {
    let card = card_only("4111111111111111").unwrap();
    assert_eq!(card.to_array(), json!({"compensationCardNumber": "4111111111111111"}));
}

#[test]
fn compensation_card_cleans_non_digit_characters() {
    let card = card_only("4111-1111-1111-1111").unwrap();
    assert_eq!(card.to_array()["compensationCardNumber"], "4111111111111111");
}

#[test]
fn compensation_card_throws_for_invalid_card_number_too_short() {
    assert_invalid(
        card_only("411111111111"),
        "Card number must be between 13 and 19 digits",
    );
}

#[test]
fn compensation_card_throws_for_failed_luhn_check() {
    assert_invalid(card_only("4111111111111112"), "Invalid card number (Luhn check failed)");
}

#[test]
fn compensation_card_throws_for_invalid_expiration_month() {
    assert_invalid(
        CompensationCard::new(CompensationCardInit {
            card_number: "4111111111111111".into(),
            exp_month: Some("13".into()),
            ..Default::default()
        }),
        "Expiration month must be between 01 and 12",
    );
}

#[test]
fn compensation_card_throws_for_invalid_expiration_year() {
    assert_invalid(
        CompensationCard::new(CompensationCardInit {
            card_number: "4111111111111111".into(),
            exp_month: Some("12".into()),
            exp_year: Some("2025".into()),
            ..Default::default()
        }),
        "Expiration year must be 2 digits",
    );
}

#[test]
fn compensation_card_throws_for_invalid_cvv() {
    assert_invalid(
        CompensationCard::new(CompensationCardInit {
            card_number: "4111111111111111".into(),
            exp_month: Some("12".into()),
            exp_year: Some("25".into()),
            cvv: Some("12".into()),
            ..Default::default()
        }),
        "CVV must be 3 or 4 digits",
    );
}

#[test]
fn compensation_card_throws_for_too_long_holder_name() {
    assert_invalid(
        CompensationCard::new(CompensationCardInit {
            card_number: "4111111111111111".into(),
            holder_name: Some("A".repeat(101)),
            ..Default::default()
        }),
        "Card holder name is too long",
    );
}

#[test]
fn compensation_card_debug_info_masks_sensitive_data() {
    let card = CompensationCard::new(CompensationCardInit {
        card_number: "4111111111111111".into(),
        exp_month: Some("12".into()),
        exp_year: Some("25".into()),
        cvv: Some("123".into()),
        ..Default::default()
    })
    .unwrap();
    let debug = format!("{card:?}");
    assert!(debug.contains(r#"card_number: "************1111""#), "{debug}");
    assert!(debug.contains(r#"cvv: Some("***")"#), "{debug}");
    assert!(!debug.contains("4111111111111111"));

    let without_cvv = format!("{:?}", card_only("4111111111111111").unwrap());
    assert!(without_cvv.contains("cvv: None"), "{without_cvv}");
}

// CompensationAccount tests

#[test]
fn compensation_account_creates_correctly() {
    let account = account(IBAN, "12345678", "Test Company", Some("305299")).unwrap();
    assert_eq!(account.iban(), IBAN);
    assert_eq!(account.okpo(), "12345678");
    assert_eq!(account.name(), "Test Company");
    assert_eq!(account.mfo(), Some("305299"));
}

#[test]
fn compensation_account_to_array_uses_compensation_account_prefix() {
    let array = account(IBAN, "12345678", "Test Company", Some("305299"))
        .unwrap()
        .to_array();
    assert_eq!(
        array,
        json!({
            "compensationAccountIban": IBAN,
            "compensationAccountMfo": "305299",
            "compensationAccountOkpo": "12345678",
            "compensationAccountName": "Test Company",
        })
    );
    let keys: Vec<&String> = array.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "compensationAccountIban",
            "compensationAccountMfo",
            "compensationAccountOkpo",
            "compensationAccountName"
        ]
    );
}

#[test]
fn compensation_account_to_array_omits_null_mfo() {
    let array = account(IBAN, "12345678", "Test Company", None).unwrap().to_array();
    assert!(array.get("compensationAccountMfo").is_none());
}

#[test]
fn compensation_account_throws_for_invalid_iban_format() {
    assert_invalid(account("INVALID", "12345678", "Test", None), "Invalid IBAN format");
}

#[test]
fn compensation_account_throws_for_invalid_iban_checksum() {
    assert_invalid(
        account("UA003223130000026007233566001", "12345678", "Test", None),
        "Invalid IBAN checksum",
    );
}

#[test]
fn compensation_account_throws_for_invalid_okpo_wrong_length() {
    assert_invalid(account(IBAN, "12345", "Test", None), "OKPO must be 8, 10, or 14 digits");
}

#[test]
fn compensation_account_accepts_8_digit_okpo() {
    assert_eq!(account(IBAN, "12345678", "Test", None).unwrap().okpo(), "12345678");
}

#[test]
fn compensation_account_accepts_10_digit_okpo() {
    assert_eq!(account(IBAN, "1234567890", "Test", None).unwrap().okpo(), "1234567890");
}

#[test]
fn compensation_account_accepts_14_digit_okpo() {
    assert_eq!(
        account(IBAN, "12345678901234", "Test", None).unwrap().okpo(),
        "12345678901234"
    );
}

#[test]
fn compensation_account_throws_for_empty_name() {
    assert_invalid(account(IBAN, "12345678", "", None), "Account name cannot be empty");
}

#[test]
fn compensation_account_throws_for_invalid_mfo() {
    assert_invalid(account(IBAN, "12345678", "Test", Some("12345")), "MFO must be 6 digits");
}

#[test]
fn compensation_account_debug_info_masks_sensitive_data() {
    let account = account(IBAN, "12345678", "Test Company", None).unwrap();
    let debug = format!("{account:?}");
    assert!(
        debug.contains(&format!("iban: \"UA21{}6001\"", "*".repeat(21))),
        "{debug}"
    );
    assert!(debug.contains(r#"okpo: "******78""#), "{debug}");
    assert!(!debug.contains(IBAN));
    assert!(!debug.contains("12345678"));
}

#[test]
fn compensation_account_iban_is_normalised_before_validation_like_php() {
    assert!(account("ua21 3223 1300 0002 6007 2335 66001", "12345678", "Test", None).is_ok());
}

#[test]
fn compensation_account_iban_checksum_treats_trailing_newline_as_a_zero_digit() {
    assert_invalid(
        account(&format!("{IBAN}\n"), "12345678", "Test", None),
        "Invalid IBAN checksum",
    );
    // PHP accepts this one: the newline is a zero digit, and 88 is the check pair that makes the sum work.
    assert!(account("UA883223130000026007233566001\n", "12345678", "Test", None).is_ok());
}

// Partner tests

#[test]
fn partner_creates_correctly() {
    let partner = partner("P001", "https://example.com", "+380501234567", "test@example.com").unwrap();
    assert_eq!(partner.partner_code(), "P001");
    assert_eq!(partner.site(), "https://example.com");
    assert_eq!(partner.phone(), "+380501234567");
    assert_eq!(partner.email(), "test@example.com");
}

#[test]
fn partner_creates_with_all_optional_fields() {
    let card = card_only("4111111111111111").unwrap();
    let account = account(IBAN, "12345678", "Test", None).unwrap();
    let partner = Partner::new(PartnerInit {
        partner_code: "P001".into(),
        site: "https://example.com".into(),
        phone: "+380501234567".into(),
        email: "test@example.com".into(),
        description: Some("A description".into()),
        compensation_card: Some(card.clone()),
        compensation_account: Some(account.clone()),
        compensation_card_token: Some("token123".into()),
    })
    .unwrap();
    assert_eq!(partner.description(), Some("A description"));
    assert_eq!(partner.compensation_card(), Some(&card));
    assert_eq!(partner.compensation_account(), Some(&account));
    assert_eq!(partner.compensation_card_token(), Some("token123"));
}

#[test]
fn partner_to_array_merges_compensation_dtos() {
    let card = card_only("4111111111111111").unwrap();
    let partner = Partner::new(PartnerInit {
        partner_code: "P001".into(),
        site: "https://example.com".into(),
        phone: "+380501234567".into(),
        email: "test@example.com".into(),
        compensation_card: Some(card),
        ..Default::default()
    })
    .unwrap();
    let array = partner.to_array();
    assert_eq!(array["partnerCode"], "P001");
    assert_eq!(array["compensationCardNumber"], "4111111111111111");
}

#[test]
fn partner_to_array_key_order() {
    let partner = Partner::new(PartnerInit {
        partner_code: "P001".into(),
        site: "https://example.com".into(),
        phone: "+380501234567".into(),
        email: "test@example.com".into(),
        description: Some("d".into()),
        compensation_card: Some(card_only("4111111111111111").unwrap()),
        compensation_account: Some(account(IBAN, "12345678", "Test", Some("305299")).unwrap()),
        compensation_card_token: Some("tok".into()),
    })
    .unwrap();
    let array = partner.to_array();
    let keys: Vec<&String> = array.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "partnerCode",
            "site",
            "phone",
            "email",
            "description",
            "compensationCardToken",
            "compensationCardNumber",
            "compensationAccountIban",
            "compensationAccountMfo",
            "compensationAccountOkpo",
            "compensationAccountName"
        ]
    );
}

#[test]
fn partner_throws_for_empty_partner_code() {
    assert_invalid(
        partner("", "https://example.com", "+380501234567", "test@example.com"),
        "Partner code cannot be empty",
    );
}

#[test]
fn partner_throws_for_invalid_site_url() {
    assert_invalid(
        partner("P001", "not-a-url", "+380501234567", "test@example.com"),
        "Site must be a valid URL",
    );
}

#[test]
fn partner_throws_for_invalid_phone() {
    assert_invalid(
        partner("P001", "https://example.com", "abc", "test@example.com"),
        "Invalid phone format",
    );
}

#[test]
fn partner_throws_for_invalid_email() {
    assert_invalid(
        partner("P001", "https://example.com", "+380501234567", "not-email"),
        "Invalid email format",
    );
}

// Merchant tests

#[test]
fn merchant_creates_correctly() {
    let merchant = merchant("https://shop.com", "+380501234567", "shop@example.com").unwrap();
    assert_eq!(merchant.site(), "https://shop.com");
    assert_eq!(merchant.phone(), "+380501234567");
    assert_eq!(merchant.email(), "shop@example.com");
}

#[test]
fn merchant_creates_with_compensation_card_token() {
    let merchant = Merchant::new(MerchantInit {
        site: "https://shop.com".into(),
        phone: "+380501234567".into(),
        email: "shop@example.com".into(),
        compensation_card_token: Some("token123".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(merchant.compensation_card_token(), Some("token123"));
}

#[test]
fn merchant_to_array_merges_compensation_dtos() {
    let account = account(IBAN, "12345678", "Test", None).unwrap();
    let merchant = Merchant::new(MerchantInit {
        site: "https://shop.com".into(),
        phone: "+380501234567".into(),
        email: "shop@example.com".into(),
        compensation_account: Some(account),
        ..Default::default()
    })
    .unwrap();
    let array = merchant.to_array();
    assert_eq!(array["site"], "https://shop.com");
    assert_eq!(array["compensationAccountIban"], IBAN);
}

#[test]
fn merchant_throws_for_invalid_site_url() {
    assert_invalid(
        merchant("bad-url", "+380501234567", "shop@example.com"),
        "Site must be a valid URL",
    );
}

#[test]
fn merchant_throws_for_invalid_phone() {
    assert_invalid(
        merchant("https://shop.com", "abc", "shop@example.com"),
        "Invalid phone format",
    );
}

#[test]
fn merchant_throws_for_invalid_email() {
    assert_invalid(
        merchant("https://shop.com", "+380501234567", "bad-email"),
        "Invalid email format",
    );
}

// AccountTransfer tests

#[test]
fn account_transfer_creates_correctly() {
    let transfer = transfer(AccountTransferInit {
        order_reference: "ORD123".into(),
        amount: 1000.50,
        account_name: "Receiver Name".into(),
        ..base_transfer()
    })
    .unwrap();
    assert_eq!(transfer.order_reference(), "ORD123");
    assert_eq!(transfer.amount(), 1000.50);
    assert_eq!(transfer.currency(), "UAH");
    assert_eq!(transfer.iban(), IBAN);
    assert_eq!(transfer.okpo(), "12345678");
    assert_eq!(transfer.account_name(), "Receiver Name");
}

#[test]
fn account_transfer_creates_with_optional_fields() {
    let transfer = transfer(AccountTransferInit {
        order_reference: "ORD123".into(),
        account_name: "Receiver".into(),
        description: Some("Payment for services".into()),
        service_url: Some("https://callback.com/webhook".into()),
        recipient_last_name: Some("Doe".into()),
        recipient_phone: Some("+380501234567".into()),
        recipient_email: Some("recipient@example.com".into()),
        ..base_transfer()
    })
    .unwrap();
    assert_eq!(transfer.description(), Some("Payment for services"));
    assert_eq!(transfer.service_url(), Some("https://callback.com/webhook"));
    assert_eq!(transfer.recipient_last_name(), Some("Doe"));
    assert_eq!(transfer.recipient_phone(), Some("+380501234567"));
    assert_eq!(transfer.recipient_email(), Some("recipient@example.com"));
}

#[test]
fn account_transfer_to_array_returns_correct_structure() {
    let array = transfer(AccountTransferInit {
        order_reference: "ORD123".into(),
        account_name: "Receiver".into(),
        ..base_transfer()
    })
    .unwrap()
    .to_array();
    assert_eq!(
        array,
        json!({
            "orderReference": "ORD123",
            "amount": 1000.0,
            "currency": "UAH",
            "iban": IBAN,
            "okpo": "12345678",
            "accountName": "Receiver",
        })
    );
    assert!(array["amount"].is_f64());
    let keys: Vec<&String> = array.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        ["orderReference", "amount", "currency", "iban", "okpo", "accountName"]
    );
}

#[test]
fn account_transfer_to_array_includes_optional_fields_when_present() {
    let array = transfer(AccountTransferInit {
        description: Some("Test payment".into()),
        ..base_transfer()
    })
    .unwrap()
    .to_array();
    assert_eq!(array["description"], "Test payment");
}

#[test]
fn account_transfer_throws_for_empty_order_reference() {
    assert_invalid(
        transfer(AccountTransferInit {
            order_reference: "".into(),
            ..base_transfer()
        }),
        "Order reference cannot be empty",
    );
}

#[test]
fn account_transfer_throws_for_order_reference_exceeding_64_chars() {
    assert_invalid(
        transfer(AccountTransferInit {
            order_reference: "A".repeat(65),
            ..base_transfer()
        }),
        "Order reference must not exceed 64 characters",
    );
}

#[test]
fn account_transfer_throws_for_zero_amount() {
    assert_invalid(
        transfer(AccountTransferInit {
            amount: 0.0,
            ..base_transfer()
        }),
        "Amount must be greater than 0",
    );
}

#[test]
fn account_transfer_throws_for_negative_amount() {
    assert_invalid(
        transfer(AccountTransferInit {
            amount: -100.0,
            ..base_transfer()
        }),
        "Amount must be greater than 0",
    );
}

#[test]
fn account_transfer_throws_for_non_uah_currency() {
    assert_invalid(
        transfer(AccountTransferInit {
            currency: "USD".into(),
            ..base_transfer()
        }),
        "P2P_ACCOUNT transfers only support UAH currency",
    );
}

#[test]
fn account_transfer_throws_for_invalid_iban() {
    assert_invalid(
        transfer(AccountTransferInit {
            iban: "INVALID".into(),
            ..base_transfer()
        }),
        "Invalid IBAN format",
    );
}

#[test]
fn account_transfer_throws_for_invalid_okpo() {
    assert_invalid(
        transfer(AccountTransferInit {
            okpo: "12345".into(),
            ..base_transfer()
        }),
        "OKPO must be 8, 10, or 14 digits",
    );
}

#[test]
fn account_transfer_accepts_14_digit_okpo() {
    let transfer = transfer(AccountTransferInit {
        okpo: "12345678901234".into(),
        ..base_transfer()
    })
    .unwrap();
    assert_eq!(transfer.okpo(), "12345678901234");
}

#[test]
fn account_transfer_throws_for_empty_account_name() {
    assert_invalid(
        transfer(AccountTransferInit {
            account_name: "".into(),
            ..base_transfer()
        }),
        "Account name cannot be empty",
    );
}

#[test]
fn account_transfer_throws_for_invalid_service_url() {
    assert_invalid(
        transfer(AccountTransferInit {
            service_url: Some("bad-url".into()),
            ..base_transfer()
        }),
        "Service URL must be a valid URL",
    );
}

#[test]
fn account_transfer_throws_for_invalid_recipient_email() {
    assert_invalid(
        transfer(AccountTransferInit {
            recipient_email: Some("bad-email".into()),
            ..base_transfer()
        }),
        "Invalid recipient email format",
    );
}

#[test]
fn account_transfer_debug_info_masks_sensitive_data() {
    let transfer = transfer(base_transfer()).unwrap();
    let debug = format!("{transfer:?}");
    assert!(
        debug.contains(&format!("iban: \"UA21{}6001\"", "*".repeat(21))),
        "{debug}"
    );
    assert!(debug.contains(r#"okpo: "******78""#), "{debug}");
    assert!(!debug.contains(IBAN));
}

// Debug masking of init structs and token-holding DTOs

const TOKEN: &str = "550e8400-e29b-41d4-a716-446655440000";

fn masked_token() -> String {
    format!("550e84{}0000", "*".repeat(TOKEN.len() - 10))
}

#[test]
fn compensation_card_init_debug_masks_card_number_and_cvv() {
    let init = CompensationCardInit {
        card_number: "4111-1111-1111-1111".into(),
        cvv: Some("123".into()),
        ..Default::default()
    };
    let debug = format!("{init:?}");
    assert!(debug.contains(r#"card_number: "************1111""#), "{debug}");
    assert!(debug.contains(r#"cvv: Some("***")"#), "{debug}");
    assert!(!debug.contains("4111"), "{debug}");
    assert!(!debug.contains("123\""), "{debug}");
}

#[test]
fn account_transfer_init_debug_masks_iban_and_okpo() {
    let debug = format!("{:?}", base_transfer());
    assert!(
        debug.contains(&format!("iban: \"UA21{}6001\"", "*".repeat(21))),
        "{debug}"
    );
    assert!(debug.contains(r#"okpo: "******78""#), "{debug}");
    assert!(!debug.contains(IBAN), "{debug}");
    assert!(!debug.contains("12345678"), "{debug}");
}

#[test]
fn partner_init_debug_masks_compensation_card_token() {
    let init = PartnerInit {
        partner_code: "P001".into(),
        compensation_card_token: Some(TOKEN.into()),
        compensation_card: Some(card_only("4111111111111111").unwrap()),
        ..Default::default()
    };
    let debug = format!("{init:?}");
    assert!(debug.contains(&masked_token()), "{debug}");
    assert!(!debug.contains(TOKEN), "{debug}");
    assert!(!debug.contains("4111111111111111"), "{debug}");
}

#[test]
fn partner_debug_masks_compensation_card_token() {
    let partner = Partner::new(PartnerInit {
        partner_code: "P001".into(),
        site: "https://example.com".into(),
        phone: "+380501234567".into(),
        email: "test@example.com".into(),
        compensation_card_token: Some(TOKEN.into()),
        ..Default::default()
    })
    .unwrap();
    let debug = format!("{partner:?}");
    assert!(debug.contains(&masked_token()), "{debug}");
    assert!(!debug.contains(TOKEN), "{debug}");
}

#[test]
fn merchant_init_debug_masks_compensation_card_token() {
    let init = MerchantInit {
        site: "https://shop.com".into(),
        compensation_card_token: Some(TOKEN.into()),
        compensation_account: Some(account(IBAN, "12345678", "Test", None).unwrap()),
        ..Default::default()
    };
    let debug = format!("{init:?}");
    assert!(debug.contains(&masked_token()), "{debug}");
    assert!(!debug.contains(TOKEN), "{debug}");
    assert!(!debug.contains(IBAN), "{debug}");
}

#[test]
fn merchant_debug_masks_compensation_card_token() {
    let merchant = Merchant::new(MerchantInit {
        site: "https://shop.com".into(),
        phone: "+380501234567".into(),
        email: "shop@example.com".into(),
        compensation_card_token: Some(TOKEN.into()),
        ..Default::default()
    })
    .unwrap();
    let debug = format!("{merchant:?}");
    assert!(debug.contains(&masked_token()), "{debug}");
    assert!(!debug.contains(TOKEN), "{debug}");
}

#[test]
fn debug_token_mask_does_not_panic_on_multibyte_tokens() {
    let partner = Partner::new(PartnerInit {
        partner_code: "P001".into(),
        site: "https://example.com".into(),
        phone: "+380501234567".into(),
        email: "test@example.com".into(),
        compensation_card_token: Some("ї".repeat(8)),
        ..Default::default()
    })
    .unwrap();
    let debug = format!("{partner:?}");
    assert!(debug.contains("******"), "{debug}");
    assert!(!debug.contains("їїїїї"), "{debug}");
    assert!(
        format!(
            "{:?}",
            MerchantInit {
                compensation_card_token: Some("її".into()),
                ..Default::default()
            }
        )
        .contains("****")
    );
}
