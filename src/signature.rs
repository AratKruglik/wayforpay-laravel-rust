//! Request, response and webhook signatures (ADR 0003).

use std::fmt;

use hmac::{Hmac, KeyInit, Mac};
use md5::Md5;
use serde_json::{Map, Value};

use crate::php::{implode, to_php_string};

const MISSING: &Value = &Value::Null;

pub struct SignatureGenerator {
    secret_key: String,
}

impl fmt::Debug for SignatureGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignatureGenerator")
            .field("secret_key", &"***")
            .finish()
    }
}

fn field<'a>(data: &'a Map<String, Value>, key: &str) -> &'a Value {
    data.get(key).unwrap_or(MISSING)
}

fn joined(data: &Map<String, Value>, key: &str) -> Value {
    match field(data, key) {
        Value::Array(items) => Value::String(implode(";", items)),
        other => Value::String(to_php_string(other)),
    }
}

fn decode_lowercase_hex(hex: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    let bytes = hex.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    bytes
        .chunks(2)
        .map(|pair| Some(digit(pair[0])? << 4 | digit(pair[1])?))
        .collect()
}

impl SignatureGenerator {
    pub fn new(secret_key: impl Into<String>) -> Self {
        Self {
            secret_key: secret_key.into(),
        }
    }

    fn mac(&self, params: &[Value]) -> Hmac<Md5> {
        let mut mac = <Hmac<Md5> as KeyInit>::new_from_slice(self.secret_key.as_bytes())
            .expect("HMAC accepts keys of any length");
        mac.update(implode(";", params).as_bytes());
        mac
    }

    pub fn generate(&self, params: &[Value]) -> String {
        self.mac(params)
            .finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Compares in constant time, like PHP `hash_equals`: only the lowercase hex that `generate` produces matches.
    pub fn verify(&self, params: &[Value], signature: &str) -> bool {
        decode_lowercase_hex(signature).is_some_and(|tag| self.mac(params).verify_slice(&tag).is_ok())
    }

    fn generate_from(&self, data: &Map<String, Value>, keys: &[&str]) -> String {
        let params: Vec<Value> = keys.iter().map(|key| field(data, key).clone()).collect();
        self.generate(&params)
    }

    fn generate_with_products(&self, data: &Map<String, Value>, mut fields: Vec<Value>) -> String {
        fields.push(joined(data, "productName"));
        fields.push(joined(data, "productCount"));
        fields.push(joined(data, "productPrice"));
        self.generate(&fields)
    }

    fn order_header(data: &Map<String, Value>) -> Vec<Value> {
        [
            "merchantAccount",
            "merchantDomainName",
            "orderReference",
            "orderDate",
            "amount",
            "currency",
        ]
        .iter()
        .map(|key| field(data, key).clone())
        .collect()
    }

    pub fn generate_for_purchase(&self, data: &Map<String, Value>) -> String {
        self.generate_with_products(data, Self::order_header(data))
    }

    pub fn generate_for_refund(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "orderReference", "amount", "currency"])
    }

    pub fn generate_for_check_status(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "orderReference"])
    }

    pub fn generate_for_currency_rates(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "orderDate"])
    }

    pub fn generate_for_remove_invoice(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "orderReference"])
    }

    pub fn generate_for_p2p_credit(&self, data: &Map<String, Value>) -> String {
        self.generate_from(
            data,
            &[
                "merchantAccount",
                "orderReference",
                "amount",
                "currency",
                "cardBeneficiary",
                "rec2Token",
            ],
        )
    }

    pub fn generate_for_settle(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "orderReference", "amount", "currency"])
    }

    pub fn generate_for_verify(&self, data: &Map<String, Value>) -> String {
        self.generate_from(
            data,
            &[
                "merchantAccount",
                "merchantDomainName",
                "orderReference",
                "amount",
                "currency",
            ],
        )
    }

    pub fn generate_for_charge(&self, data: &Map<String, Value>) -> String {
        let mut fields = Self::order_header(data);
        if !field(data, "card").is_null() {
            for key in ["card", "expMonth", "expYear", "cardCvv", "cardHolder"] {
                fields.push(field(data, key).clone());
            }
        }
        self.generate_with_products(data, fields)
    }

    pub fn generate_for_service_url(&self, data: &Map<String, Value>) -> String {
        self.generate_from(
            data,
            &[
                "merchantAccount",
                "orderReference",
                "amount",
                "currency",
                "authCode",
                "cardPan",
                "transactionStatus",
                "reasonCode",
            ],
        )
    }

    pub fn generate_response_signature(&self, order_reference: &str, status: &str, time: i64) -> String {
        self.generate(&[Value::from(order_reference), Value::from(status), Value::from(time)])
    }

    pub fn generate_for_add_partner(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "partnerCode", "phone", "email"])
    }

    pub fn generate_for_partner_info(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "partnerCode"])
    }

    pub fn generate_for_update_partner(&self, data: &Map<String, Value>) -> String {
        self.generate_for_partner_info(data)
    }

    pub fn generate_for_add_merchant(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount", "site", "phone", "email"])
    }

    pub fn generate_for_merchant_balance(&self, data: &Map<String, Value>) -> String {
        self.generate_from(data, &["merchantAccount"])
    }

    pub fn generate_for_p2p_account(&self, data: &Map<String, Value>) -> String {
        self.generate_from(
            data,
            &[
                "merchantAccount",
                "orderReference",
                "amount",
                "currency",
                "iban",
                "okpo",
                "accountName",
            ],
        )
    }
}
