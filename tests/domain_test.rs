mod common;

use serde_json::{Map, Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::validate::{self, matches_php_pattern};
use wayforpay_laravel::domain::{
    Card, CardToken, Client, ClientInit, CompensationAccount, CurrencyRates, Product, Transaction, TransactionInit,
};

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) {
    match result {
        Err(error @ Error::InvalidArgument(_)) => assert_eq!(error.to_string(), message),
        other => panic!("expected InvalidArgument({message:?}), got {other:?}"),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs() as i64
}

fn transaction(order_reference: &str, amount: f64, currency: &str, order_date: i64) -> TransactionInit {
    TransactionInit {
        order_reference: order_reference.into(),
        amount,
        currency: currency.into(),
        order_date,
        ..Default::default()
    }
}

fn card(number: &str, month: &str, year: &str, cvv: &str) -> Result<Card, Error> {
    Card::new(number, month, year, cvv, None)
}

fn rates_map(value: Value) -> Map<String, Value> {
    value.as_object().expect("object").clone()
}

// Product tests

#[test]
fn product_dto_creates_correctly() {
    let product = Product::new("Test Item", 100.50, 2).unwrap();
    assert_eq!(product.name(), "Test Item");
    assert_eq!(product.price(), 100.50);
    assert_eq!(product.count(), 2);
}

#[test]
fn product_throws_exception_for_empty_name() {
    assert_invalid(Product::new("", 100.0, 1), "Product name cannot be empty");
}

#[test]
fn product_throws_exception_for_negative_price() {
    assert_invalid(Product::new("Item", -10.0, 1), "Product price cannot be negative");
}

#[test]
fn product_throws_exception_for_zero_count() {
    assert_invalid(Product::new("Item", 100.0, 0), "Product count must be at least 1");
}

#[test]
fn product_allows_zero_price() {
    let product = Product::new("Free Item", 0.0, 1).unwrap();
    assert_eq!(product.price(), 0.0);
}

#[test]
fn product_name_limit_counts_bytes() {
    assert_invalid(
        Product::new("ї".repeat(128), 1.0, 1),
        "Product name is too long (max 255 characters)",
    );
    assert!(Product::new("ї".repeat(127), 1.0, 1).is_ok());
}

#[test]
fn product_to_array_keeps_float_price_and_key_order() {
    let array = Product::new("Item", 100.0, 3).unwrap().to_array();
    assert_eq!(
        wayforpay_laravel::php::json_encode(&array),
        r#"{"name":"Item","price":100,"count":3}"#
    );
    assert!(array["price"].is_f64());
    assert!(array["count"].is_i64());
}

// Client tests

#[test]
fn client_dto_handles_nullable_fields() {
    let client = Client::new(ClientInit {
        name_first: Some("John".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(client.name_first(), Some("John"));
    assert_eq!(client.email(), None);

    assert_eq!(client.to_array(), json!({"clientFirstName": "John"}));
}

#[test]
fn client_throws_exception_for_invalid_email() {
    assert_invalid(
        Client::new(ClientInit {
            email: Some("not-an-email".into()),
            ..Default::default()
        }),
        "Invalid email format",
    );
}

#[test]
fn client_throws_exception_for_invalid_phone() {
    assert_invalid(
        Client::new(ClientInit {
            phone: Some("abc".into()),
            ..Default::default()
        }),
        "Invalid phone format",
    );
}

#[test]
fn client_accepts_valid_email_and_phone() {
    let client = Client::new(ClientInit {
        email: Some("test@example.com".into()),
        phone: Some("+380501234567".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(client.email(), Some("test@example.com"));
    assert_eq!(client.phone(), Some("+380501234567"));
}

#[test]
fn client_throws_exception_for_invalid_country_code() {
    assert_invalid(
        Client::new(ClientInit {
            country: Some("Ukraine".into()),
            ..Default::default()
        }),
        "Country must be a 2-3 letter ISO code",
    );
}

#[test]
fn client_accepts_valid_country_code() {
    let client = Client::new(ClientInit {
        country: Some("UA".into()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(client.country(), Some("UA"));
}

#[test]
fn client_validates_in_php_order_and_counts_name_bytes() {
    let both_bad = Client::new(ClientInit {
        email: Some("bad".into()),
        phone: Some("abc".into()),
        ..Default::default()
    });
    assert_invalid(both_bad, "Invalid email format");

    assert_invalid(
        Client::new(ClientInit {
            name_first: Some("ї".repeat(51)),
            ..Default::default()
        }),
        "First name is too long (max 100 characters)",
    );
    assert_invalid(
        Client::new(ClientInit {
            name_last: Some("a".repeat(101)),
            ..Default::default()
        }),
        "Last name is too long (max 100 characters)",
    );
}

#[test]
fn client_to_array_key_order_and_empty_strings_kept() {
    let client = Client::new(ClientInit {
        name_first: Some("A".into()),
        name_last: Some("B".into()),
        email: Some("a@b.co".into()),
        phone: Some("123456".into()),
        address: Some("".into()),
        city: Some("Kyiv".into()),
        country: Some("UA".into()),
    })
    .unwrap();
    let array = client.to_array();
    let keys: Vec<&String> = array.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "clientFirstName",
            "clientLastName",
            "clientEmail",
            "clientPhone",
            "clientAddress",
            "clientCity",
            "clientCountry"
        ]
    );
    assert_eq!(array["clientAddress"], "");
}

// Transaction tests

#[test]
fn transaction_manages_products() {
    let mut tx = Transaction::new(transaction("REF123", 200.0, "UAH", now())).unwrap();

    tx.add_product(Product::new("Item 1", 100.0, 1).unwrap());
    tx.add_product(Product::new("Item 2", 100.0, 1).unwrap());

    assert_eq!(tx.get_products().unwrap().len(), 2);
}

#[test]
fn transaction_throws_exception_for_empty_order_reference() {
    assert_invalid(
        Transaction::new(transaction("", 100.0, "UAH", now())),
        "Order reference cannot be empty",
    );
}

#[test]
fn transaction_throws_exception_for_zero_amount() {
    assert_invalid(
        Transaction::new(transaction("ORD1", 0.0, "UAH", now())),
        "Amount must be greater than 0",
    );
}

#[test]
fn transaction_throws_exception_for_negative_amount() {
    assert_invalid(
        Transaction::new(transaction("ORD1", -50.0, "UAH", now())),
        "Amount must be greater than 0",
    );
}

#[test]
fn transaction_throws_exception_for_invalid_currency() {
    assert_invalid(
        Transaction::new(transaction("ORD1", 100.0, "INVALID", now())),
        "Invalid currency. Supported: UAH, USD, EUR, PLN, GBP",
    );
}

#[test]
fn transaction_accepts_valid_currencies() {
    for currency in ["UAH", "USD", "EUR", "PLN", "GBP"] {
        let tx = Transaction::new(transaction("ORD1", 100.0, currency, now())).unwrap();
        assert_eq!(tx.currency(), currency);
    }
}

#[test]
fn transaction_throws_exception_when_no_products_added() {
    let tx = Transaction::new(transaction("ORD1", 100.0, "UAH", now())).unwrap();
    assert_invalid(tx.get_products(), "Transaction must have at least one product");
}

#[test]
fn transaction_throws_exception_for_invalid_order_date() {
    assert_invalid(
        Transaction::new(transaction("ORD1", 100.0, "UAH", -1)),
        "Order date must be a valid Unix timestamp",
    );
}

#[test]
fn transaction_set_products_replaces_the_list() {
    let mut tx = Transaction::new(transaction("ORD1", 100.0, "UAH", now())).unwrap();
    tx.add_product(Product::new("Old", 1.0, 1).unwrap());
    tx.set_products(vec![Product::new("New", 2.0, 2).unwrap()]);
    let products = tx.get_products().unwrap();
    assert_eq!(products.len(), 1);
    assert_eq!(products[0].name(), "New");
}

#[test]
fn transaction_validates_in_php_order() {
    let init = |f: fn(&mut TransactionInit)| {
        let mut init = transaction("ORD1", 100.0, "UAH", now());
        f(&mut init);
        Transaction::new(init)
    };
    assert_invalid(
        init(|i| i.order_timeout = Some(0)),
        "Order timeout must be greater than 0",
    );
    assert_invalid(
        init(|i| i.order_lifetime = Some(-5)),
        "Order lifetime must be greater than 0",
    );
    assert_invalid(
        init(|i| i.regular_amount = Some(0.0)),
        "Regular amount must be greater than 0",
    );
    assert_invalid(init(|i| i.regular_count = Some(0)), "Regular count must be at least 1");
    assert_invalid(
        Transaction::new(TransactionInit {
            order_reference: "a".repeat(65),
            amount: -1.0,
            currency: "XXX".into(),
            ..Default::default()
        }),
        "Order reference must not exceed 64 characters",
    );
    assert_invalid(
        Transaction::new(transaction("ORD1", -1.0, "XXX", 0)),
        "Amount must be greater than 0",
    );
    assert_invalid(
        Transaction::new(transaction("ORD1", 1.0, "XXX", 0)),
        "Invalid currency. Supported: UAH, USD, EUR, PLN, GBP",
    );
}

// holdTimeout tests

#[test]
fn transaction_accepts_hold_timeout_at_minimum_boundary() {
    let tx = Transaction::new(TransactionInit {
        hold_timeout: Some(60),
        ..transaction("ORD1", 100.0, "UAH", now())
    })
    .unwrap();
    assert_eq!(tx.hold_timeout(), Some(60));
}

#[test]
fn transaction_accepts_hold_timeout_at_maximum_boundary() {
    let tx = Transaction::new(TransactionInit {
        hold_timeout: Some(1728000),
        ..transaction("ORD1", 100.0, "UAH", now())
    })
    .unwrap();
    assert_eq!(tx.hold_timeout(), Some(1728000));
}

#[test]
fn transaction_accepts_null_hold_timeout() {
    let tx = Transaction::new(transaction("ORD1", 100.0, "UAH", now())).unwrap();
    assert_eq!(tx.hold_timeout(), None);
}

#[test]
fn transaction_throws_exception_for_hold_timeout_below_minimum() {
    assert_invalid(
        Transaction::new(TransactionInit {
            hold_timeout: Some(59),
            ..transaction("ORD1", 100.0, "UAH", now())
        }),
        "Hold timeout must be between 60 and 1728000",
    );
}

#[test]
fn transaction_throws_exception_for_hold_timeout_above_maximum() {
    assert_invalid(
        Transaction::new(TransactionInit {
            hold_timeout: Some(1728001),
            ..transaction("ORD1", 100.0, "UAH", now())
        }),
        "Hold timeout must be between 60 and 1728000",
    );
}

// Card tests

#[test]
fn card_dto_creates_correctly_with_valid_data() {
    let card = Card::new("4111111111111111", "12", "25", "123", Some("John Doe".into())).unwrap();
    assert_eq!(card.card_number(), "4111111111111111");
    assert_eq!(card.exp_month(), "12");
    assert_eq!(card.exp_year(), "25");
    assert_eq!(card.cvv(), "123");
    assert_eq!(card.holder_name(), Some("John Doe"));
}

#[test]
fn card_to_array_returns_clean_card_number() {
    let card = card("4111-1111-1111-1111", "12", "25", "123").unwrap();
    assert_eq!(card.to_array()["card"], "4111111111111111");
}

#[test]
fn card_to_array_key_order_and_null_holder() {
    let with_holder = Card::new("4111111111111111", "12", "25", "123", Some("J".into())).unwrap();
    let keys: Vec<String> = with_holder.to_array().as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["card", "expMonth", "expYear", "cardCvv", "cardHolder"]);
    let without = card("4111111111111111", "12", "25", "123").unwrap();
    assert!(without.to_array().get("cardHolder").is_none());
}

#[test]
fn card_throws_exception_for_invalid_card_number_too_short() {
    assert_invalid(
        card("411111111111", "12", "25", "123"),
        "Card number must be between 13 and 19 digits",
    );
}

#[test]
fn card_throws_exception_for_invalid_card_number_luhn_check() {
    assert_invalid(
        card("4111111111111112", "12", "25", "123"),
        "Invalid card number (Luhn check failed)",
    );
}

#[test]
fn card_throws_exception_for_invalid_expiration_month() {
    assert_invalid(
        card("4111111111111111", "13", "25", "123"),
        "Expiration month must be between 01 and 12",
    );
}

#[test]
fn card_throws_exception_for_invalid_expiration_year_format() {
    assert_invalid(
        card("4111111111111111", "12", "2025", "123"),
        "Expiration year must be 2 digits",
    );
}

#[test]
fn card_throws_exception_for_invalid_cvv() {
    assert_invalid(card("4111111111111111", "12", "25", "12"), "CVV must be 3 or 4 digits");
}

#[test]
fn card_accepts_4_digit_cvv_amex() {
    let card = card("378282246310005", "12", "25", "1234").unwrap();
    assert_eq!(card.cvv(), "1234");
}

#[test]
fn card_debug_info_masks_sensitive_data() {
    let card = card("4111111111111111", "12", "25", "123").unwrap();
    let debug = format!("{card:?}");
    assert!(debug.contains(r#"card_number: "************1111""#), "{debug}");
    assert!(debug.contains(r#"cvv: "***""#), "{debug}");
    assert!(!debug.contains("4111111111111111"));
    assert!(!debug.contains("123\""));
}

#[test]
fn card_throws_exception_for_too_long_holder_name() {
    assert_invalid(
        Card::new("4111111111111111", "12", "25", "123", Some("A".repeat(101))),
        "Card holder name is too long",
    );
}

#[test]
fn card_luhn_ignores_non_digits_like_php_int_cast() {
    assert!(Card::is_valid_luhn("4111111111111111"));
    assert!(!Card::is_valid_luhn("4111111111111112"));
    assert!(Card::is_valid_luhn(""));
    assert_eq!(
        Card::is_valid_luhn("4111a111111111111"),
        Card::is_valid_luhn("4111011111111111")
    );
}

// CardToken tests

#[test]
fn card_token_throws_exception_for_empty_string() {
    assert_invalid(CardToken::new(""), "Card token cannot be empty");
}

#[test]
fn card_token_throws_exception_for_whitespace_only_string() {
    assert_invalid(CardToken::new("   "), "Card token cannot be empty");
}

#[test]
fn card_token_throws_exception_for_token_exceeding_max_length() {
    assert_invalid(
        CardToken::new("a".repeat(256)),
        "Card token cannot exceed 255 characters",
    );
}

#[test]
fn card_token_throws_exception_for_invalid_characters() {
    assert_invalid(
        CardToken::new("tok en/with spaces?"),
        "Card token contains invalid characters",
    );
}

#[test]
fn card_token_accepts_a_valid_uuid_like_token() {
    let token = CardToken::new("550e8400-e29b-41d4-a716-446655440000").unwrap();
    assert_eq!(token.rec_token(), "550e8400-e29b-41d4-a716-446655440000");
}

#[test]
fn card_token_to_array_returns_exactly_rec_token_key() {
    let token = CardToken::new("550e8400-e29b-41d4-a716-446655440000").unwrap();
    assert_eq!(
        token.to_array(),
        json!({"recToken": "550e8400-e29b-41d4-a716-446655440000"})
    );
}

#[test]
fn card_token_debug_info_masks_middle_of_a_long_token() {
    let token = CardToken::new("550e8400-e29b-41d4-a716-446655440000").unwrap();
    let debug = format!("{token:?}");
    assert!(debug.contains("\"550e84"), "{debug}");
    assert!(debug.contains("0000\""), "{debug}");
    assert!(!debug.contains("e29b-41d4-a716"));
}

#[test]
fn card_token_debug_info_fully_masks_a_short_token_without_warning_or_leak() {
    let token = CardToken::new("abc123").unwrap();
    let debug = format!("{token:?}");
    assert!(debug.contains(r#""******""#), "{debug}");
    assert!(!debug.contains("abc123"));
}

// CurrencyRates tests

#[test]
fn currency_rates_dto_creates_correctly() {
    let rates = CurrencyRates::new(1519115604, rates_map(json!({"USD": 26.45, "EUR": 29.76}))).unwrap();

    assert_eq!(rates.rates_date(), 1519115604);
    assert_eq!(
        Value::Object(rates.rates().clone()),
        json!({"USD": 26.45, "EUR": 29.76})
    );
    assert_eq!(rates.rates().keys().collect::<Vec<_>>(), ["USD", "EUR"]);
}

#[test]
fn currency_rates_allows_an_empty_rates_map() {
    let rates = CurrencyRates::new(1519115604, Map::new()).unwrap();

    assert!(rates.rates().is_empty());
}

#[test]
fn currency_rates_throws_exception_for_zero_rates_date() {
    assert_invalid(
        CurrencyRates::new(0, Map::new()),
        "Rates date must be a positive unix timestamp",
    );
}

#[test]
fn currency_rates_throws_exception_for_negative_rates_date() {
    assert_invalid(
        CurrencyRates::new(-1, Map::new()),
        "Rates date must be a positive unix timestamp",
    );
}

const BAD_KEY: &str = "Currency rate key must be a 3-letter uppercase code";
const BAD_VALUE: &str = "Currency rate value must be a finite non-negative float";

#[test]
fn currency_rates_throws_exception_for_lowercase_currency_key() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"usd": 26.45}))),
        BAD_KEY,
    );
}

#[test]
fn currency_rates_throws_exception_for_a_2_letter_currency_key() {
    assert_invalid(CurrencyRates::new(1519115604, rates_map(json!({"US": 26.45}))), BAD_KEY);
}

#[test]
fn currency_rates_throws_exception_for_an_integer_keyed_rate() {
    assert_invalid(CurrencyRates::new(1519115604, rates_map(json!({"0": 26.45}))), BAD_KEY);
}

#[test]
fn currency_rates_throws_exception_for_a_non_float_rate_value() {
    assert_invalid(CurrencyRates::new(1519115604, rates_map(json!({"USD": 26}))), BAD_VALUE);
}

#[test]
fn currency_rates_throws_exception_for_a_string_rate_value() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"USD": "26.45"}))),
        BAD_VALUE,
    );
}

// serde_json cannot hold a non-finite number: `json!` turns INF, -INF and NAN into null.
#[test]
fn currency_rates_throws_exception_for_an_infinite_rate_value() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"USD": f64::INFINITY}))),
        BAD_VALUE,
    );
}

#[test]
fn currency_rates_throws_exception_for_a_negative_infinite_rate_value() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"USD": f64::NEG_INFINITY}))),
        BAD_VALUE,
    );
}

#[test]
fn currency_rates_throws_exception_for_a_nan_rate_value() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"USD": f64::NAN}))),
        BAD_VALUE,
    );
}

#[test]
fn currency_rates_throws_exception_for_a_negative_rate_value() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"USD": -1.0}))),
        BAD_VALUE,
    );
}

#[test]
fn currency_rates_accepts_a_zero_rate_value() {
    let rates = CurrencyRates::new(1519115604, rates_map(json!({"USD": 0.0}))).unwrap();

    assert_eq!(Value::Object(rates.rates().clone()), json!({"USD": 0.0}));
}

#[test]
fn currency_rates_accepts_an_integer_beyond_i64_like_php_float() {
    let parsed: Value = serde_json::from_str(r#"{"USD": 9223372036854775808}"#).unwrap();
    assert!(CurrencyRates::new(1519115604, rates_map(parsed)).is_ok());
    let in_range: Value = serde_json::from_str(r#"{"USD": 9223372036854775807}"#).unwrap();
    assert_invalid(CurrencyRates::new(1519115604, rates_map(in_range)), BAD_VALUE);
}

#[test]
fn currency_rates_key_regex_rejects_trailing_newline() {
    assert_invalid(
        CurrencyRates::new(1519115604, rates_map(json!({"USD\n": 1.0}))),
        BAD_KEY,
    );
}

// PHP regex parity

#[test]
fn month_regex_accepts_trailing_newline_like_php() {
    assert!(validate::assert_valid_exp_month("01\n").is_ok());
    assert!(validate::assert_valid_exp_month("01\n\n").is_err());
    assert!(validate::assert_valid_exp_month("01\r\n").is_err());
}

const SERVICE_PATTERNS: [&str; 2] = [r"/^\d{2}\.\d{2}\.\d{4}$/", "/^[A-Za-z]{3}$/D"];

#[test]
fn domain_regexes_match_php() {
    let fixture = common::fixture("filters.json");
    let rows = fixture["regex"].as_array().expect("regex rows");
    let mut checked = 0;
    for row in rows {
        let pattern = row["pattern"].as_str().unwrap();
        let input = row["input"].as_str().unwrap();
        if SERVICE_PATTERNS.contains(&pattern) {
            continue;
        }
        if pattern == r"/\D/" {
            assert_eq!(
                validate::strip_non_digits(input),
                row["replaced"].as_str().unwrap(),
                "{input:?}"
            );
            continue;
        }
        let expected = row["matches"].as_bool().unwrap();
        let actual = matches_php_pattern(pattern, input).unwrap_or_else(|| panic!("unmapped pattern {pattern}"));
        assert_eq!(actual, expected, "{pattern} on {input:?}");
        checked += 1;
    }
    assert!(checked > 100, "only {checked} rows checked");
}

#[test]
fn domain_validators_match_php_regex_fixture() {
    let fixture = common::fixture("filters.json");
    for row in fixture["regex"].as_array().unwrap() {
        let pattern = row["pattern"].as_str().unwrap();
        let input = row["input"].as_str().unwrap();
        let expected = row["matches"].as_bool().unwrap();
        let actual = match pattern {
            "/^(0[1-9]|1[0-2])$/" => validate::assert_valid_exp_month(input).is_ok(),
            r"/^\d{2}$/" => validate::assert_valid_exp_year(input).is_ok(),
            r"/^\d{3,4}$/" => validate::assert_valid_cvv(input).is_ok(),
            r"/^\+?[\d\s\-()]{6,20}$/" => validate::assert_valid_phone(input).is_ok(),
            "/^[A-Z]{2,3}$/" => Client::new(ClientInit {
                country: Some(input.into()),
                ..Default::default()
            })
            .is_ok(),
            r"/^\d{8}$|^\d{10}$|^\d{14}$/" => CompensationAccount::validate_okpo(input).is_ok(),
            r"/^[A-Za-z0-9._:\-]+$/D" => CardToken::new(input).is_ok(),
            _ => continue,
        };
        assert_eq!(actual, expected, "{pattern} on {input:?}");
    }
}
