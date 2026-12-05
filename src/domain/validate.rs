//! Validators shared by the DTOs.

use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::Error;
use crate::domain::Card;
use crate::php;

/// The currency codes WayForPay accepts.
pub const VALID_CURRENCIES: [&str; 5] = ["UAH", "USD", "EUR", "PLN", "GBP"];

// PCRE without `/D` lets `$` match before one trailing "\n", which is `\n?\z` here; `/D` is plain `\z`.
// `(?-u)` keeps `\d` and `\s` ASCII-only, as PCRE without `/u` does.
macro_rules! php_pattern {
    ($name:ident, $regex:literal) => {
        pub(crate) static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($regex).expect("valid pattern"));
    };
}

php_pattern!(MONTH, r"(?-u)^(?:0[1-9]|1[0-2])\n?\z");
php_pattern!(YEAR, r"(?-u)^\d{2}\n?\z");
php_pattern!(CVV, r"(?-u)^\d{3,4}\n?\z");
php_pattern!(PHONE, r"(?-u)^\+?[\d\s\-()]{6,20}\n?\z");
php_pattern!(COUNTRY, r"(?-u)^[A-Z]{2,3}\n?\z");
php_pattern!(IBAN, r"(?-u)^[A-Z]{2}\d{2}[A-Z0-9]{4,30}\n?\z");
php_pattern!(OKPO, r"(?-u)^\d{8}\n?\z|^\d{10}\n?\z|^\d{14}\n?\z");
php_pattern!(MFO, r"(?-u)^\d{6}\n?\z");
php_pattern!(CARD_TOKEN, r"(?-u)^[A-Za-z0-9._:\-]+\z");
php_pattern!(CURRENCY_KEY, r"(?-u)^[A-Z]{3}\z");

pub(crate) fn is_match(pattern: &Regex, subject: &str) -> bool {
    pattern.is_match(subject.as_bytes())
}

/// Runs the port of a domain regex, given as the PHP literal that `filters.json` records.
#[doc(hidden)]
pub fn matches_php_pattern(pattern: &str, subject: &str) -> Option<bool> {
    let regex: &Regex = match pattern {
        "/^(0[1-9]|1[0-2])$/" => &MONTH,
        r"/^\d{2}$/" => &YEAR,
        r"/^\d{3,4}$/" => &CVV,
        r"/^\+?[\d\s\-()]{6,20}$/" => &PHONE,
        "/^[A-Z]{2,3}$/" => &COUNTRY,
        r"/^[A-Z]{2}\d{2}[A-Z0-9]{4,30}$/" => &IBAN,
        r"/^\d{8}$|^\d{10}$|^\d{14}$/" => &OKPO,
        r"/^\d{6}$/" => &MFO,
        r"/^[A-Za-z0-9._:\-]+$/D" => &CARD_TOKEN,
        "/^[A-Z]{3}$/D" => &CURRENCY_KEY,
        _ => return None,
    };
    Some(is_match(regex, subject))
}

pub(crate) fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

/// PHP `trim($s) === ''`, which strips only space, `\t`, `\n`, `\r`, `\0` and `\x0B`.
pub fn is_blank(s: &str) -> bool {
    s.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0B))
}

/// Drops every character that is not an ASCII digit.
pub fn strip_non_digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

pub(crate) fn mask_card_number(clean: &str) -> String {
    let tail = clean.len().saturating_sub(4);
    format!("{}{}", "*".repeat(tail), &clean[tail..])
}

// Works on bytes, so unvalidated multi-byte input cannot panic.
pub(crate) fn mask_token(token: &str) -> String {
    let bytes = token.as_bytes();
    let length = bytes.len();
    if length <= 10 {
        return "*".repeat(length);
    }
    format!(
        "{}{}{}",
        String::from_utf8_lossy(&bytes[..6]),
        "*".repeat(length - 10),
        String::from_utf8_lossy(&bytes[length - 4..])
    )
}

/// Fails with `Error::InvalidArgument` unless the order reference is valid.
pub fn validate_order_reference(order_reference: &str) -> Result<(), Error> {
    if is_blank(order_reference) {
        return Err(invalid("Order reference cannot be empty"));
    }
    if order_reference.len() > 64 {
        return Err(invalid("Order reference must not exceed 64 characters"));
    }
    Ok(())
}

/// Fails with `Error::InvalidArgument` unless the currency is valid.
pub fn validate_currency(currency: &str) -> Result<(), Error> {
    if VALID_CURRENCIES.contains(&currency) {
        return Ok(());
    }
    Err(invalid(format!(
        "Invalid currency. Supported: {}",
        VALID_CURRENCIES.join(", ")
    )))
}

/// Fails with `Error::InvalidArgument` unless the phone is valid.
pub fn validate_phone(phone: &str) -> Result<(), Error> {
    if is_match(&PHONE, phone) {
        return Ok(());
    }
    Err(invalid("Invalid phone format"))
}

/// Fails with `Error::InvalidArgument` unless the email is valid.
pub fn validate_email(email: &str) -> Result<(), Error> {
    if php::filter_validate_email(email) {
        return Ok(());
    }
    Err(invalid("Invalid email format"))
}

/// Fails with `Error::InvalidArgument` unless the url is valid.
pub fn validate_url(url: &str, field_name: &str) -> Result<(), Error> {
    if php::filter_validate_url(url) {
        return Ok(());
    }
    Err(invalid(format!("{field_name} must be a valid URL")))
}

/// Validates a number already stripped of non-digits.
pub fn validate_card_number(clean_number: &str) -> Result<(), Error> {
    let length = clean_number.len();
    if !(13..=19).contains(&length) {
        return Err(invalid("Card number must be between 13 and 19 digits"));
    }
    if !Card::is_valid_luhn(clean_number) {
        return Err(invalid("Invalid card number (Luhn check failed)"));
    }
    Ok(())
}

/// Fails with `Error::InvalidArgument` unless the exp month is valid.
pub fn validate_exp_month(exp_month: &str) -> Result<(), Error> {
    if is_match(&MONTH, exp_month) {
        return Ok(());
    }
    Err(invalid("Expiration month must be between 01 and 12"))
}

/// Fails with `Error::InvalidArgument` unless the exp year is valid.
pub fn validate_exp_year(exp_year: &str) -> Result<(), Error> {
    if is_match(&YEAR, exp_year) {
        return Ok(());
    }
    Err(invalid("Expiration year must be 2 digits"))
}

/// Fails with `Error::InvalidArgument` unless the cvv is valid.
pub fn validate_cvv(cvv: &str) -> Result<(), Error> {
    if is_match(&CVV, cvv) {
        return Ok(());
    }
    Err(invalid("CVV must be 3 or 4 digits"))
}

/// Fails with `Error::InvalidArgument` unless the holder name is valid.
pub fn validate_holder_name(holder_name: &str) -> Result<(), Error> {
    if holder_name.len() > 100 {
        return Err(invalid("Card holder name is too long"));
    }
    Ok(())
}
