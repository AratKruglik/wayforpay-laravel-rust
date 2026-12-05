//! MMS partner and merchant management.

use std::sync::{Arc, LazyLock};

use async_trait::async_trait;
use laravel::time::ExactDuration;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::Error;
use crate::api::MmsApi;
use crate::config::WayForPayConfig;
use crate::domain::{Merchant, Partner};
use crate::http::{parse_response, post_json};
use crate::signature::SignatureGenerator;

const BASE_URL: &str = "https://api.wayforpay.com/mms/";

const ALLOWED_UPDATE_FIELDS: [&str; 15] = [
    "site",
    "phone",
    "email",
    "description",
    "compensationCardNumber",
    "compensationCardExpYear",
    "compensationCardExpMonth",
    "compensationCardCvv",
    "compensationCardHolder",
    "compensationCardToken",
    "compensationAccount",
    "compensationAccountIban",
    "compensationAccountMfo",
    "compensationAccountOkpo",
    "compensationAccountName",
];

/// The marketplace (MMS) API client.
pub struct MmsService {
    signature: Arc<SignatureGenerator>,
    merchant_account: String,
    timeout: ExactDuration,
}

impl MmsService {
    /// Builds the service from a signature generator and the configuration.
    pub fn new(signature: Arc<SignatureGenerator>, config: &WayForPayConfig) -> Self {
        Self {
            signature,
            merchant_account: config.merchant_account.clone(),
            timeout: config.timeout,
        }
    }

    /// Registers a partner.
    pub async fn add_partner(&self, partner: &Partner) -> Result<Value, Error> {
        let mut data = self.account_data();
        data.extend(object(partner.to_value()));

        let signature = self.signature.generate_for_add_partner(&signed_fields([
            ("merchantAccount", &self.merchant_account),
            ("partnerCode", partner.partner_code()),
            ("phone", partner.phone()),
            ("email", partner.email()),
        ]));
        data.insert("merchantSignature".into(), json!(signature));

        self.send_mms_request("addPartner.php", data).await
    }

    /// Fetches a partner by its code.
    pub async fn partner_info(&self, partner_code: &str) -> Result<Value, Error> {
        let mut data = self.account_data();
        data.insert("partnerCode".into(), json!(partner_code));
        let signature = self.signature.generate_for_partner_info(&data);
        data.insert("merchantSignature".into(), json!(signature));

        self.send_mms_request("partnerInfo.php", data).await
    }

    /// Updates the given fields of a partner.
    pub async fn update_partner(&self, partner_code: &str, updates: &Map<String, Value>) -> Result<Value, Error> {
        let mut data: Map<String, Value> = updates
            .iter()
            .filter(|(key, _)| ALLOWED_UPDATE_FIELDS.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        data.extend(self.account_data());
        data.insert("merchantAccountEdit".into(), json!(partner_code));

        let signature = self.signature.generate_for_update_partner(&signed_fields([
            ("merchantAccount", &self.merchant_account),
            ("partnerCode", partner_code),
        ]));
        data.insert("merchantSignature".into(), json!(signature));

        self.send_mms_request("updatePartner.php", data).await
    }

    /// Registers a merchant.
    pub async fn add_merchant(&self, merchant: &Merchant) -> Result<Value, Error> {
        let mut data = self.account_data();
        data.extend(object(merchant.to_value()));

        let signature = self.signature.generate_for_add_merchant(&signed_fields([
            ("merchantAccount", &self.merchant_account),
            ("site", merchant.site()),
            ("phone", merchant.phone()),
            ("email", merchant.email()),
        ]));
        data.insert("merchantSignature".into(), json!(signature));

        self.send_mms_request("addMerchant.php", data).await
    }

    /// Fetches the information of a merchant.
    pub async fn merchant_info(&self, merchant_account_info: &str, secret_key: &str) -> Result<Value, Error> {
        let mut data = self.account_data();
        data.insert("merchantAccountInfo".into(), json!(merchant_account_info));
        data.insert("secretKey".into(), json!(secret_key));

        self.send_mms_request("merchantInfo.php", data).await
    }

    /// Fetches the merchant balance up to a date.
    pub async fn merchant_balance(&self, to_date: Option<&str>) -> Result<Value, Error> {
        let mut data = self.account_data();
        let signature = self.signature.generate_for_merchant_balance(&data);
        data.insert("merchantSignature".into(), json!(signature));

        if let Some(to_date) = to_date {
            // PHP `$` also matches before one trailing newline, and PHP `\d` is ASCII-only without `/u`.
            static TO_DATE: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"^[0-9]{2}\.[0-9]{2}\.[0-9]{4}\n?\z").unwrap());
            if !TO_DATE.is_match(to_date) {
                return Err(Error::InvalidArgument("toDate must be in dd.mm.yyyy format".into()));
            }
            data.insert("toDate".into(), json!(to_date));
        }

        self.send_mms_request("merchantBalance.php", data).await
    }

    fn account_data(&self) -> Map<String, Value> {
        Map::from_iter([("merchantAccount".to_string(), json!(self.merchant_account))])
    }

    async fn send_mms_request(&self, endpoint: &str, data: Map<String, Value>) -> Result<Value, Error> {
        let response = post_json(&format!("{BASE_URL}{endpoint}"), &Value::Object(data), self.timeout).await?;
        parse_response(&response, "MMS API", None)
    }
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => unreachable!("DTO `to_value` always returns an object"),
    }
}

fn signed_fields<const N: usize>(fields: [(&str, &str); N]) -> Map<String, Value> {
    fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), json!(value)))
        .collect()
}

#[async_trait]
impl MmsApi for MmsService {
    async fn add_partner(&self, partner: &Partner) -> Result<Value, Error> {
        Self::add_partner(self, partner).await
    }

    async fn partner_info(&self, partner_code: &str) -> Result<Value, Error> {
        Self::partner_info(self, partner_code).await
    }

    async fn update_partner(&self, partner_code: &str, updates: &Map<String, Value>) -> Result<Value, Error> {
        Self::update_partner(self, partner_code, updates).await
    }

    async fn add_merchant(&self, merchant: &Merchant) -> Result<Value, Error> {
        Self::add_merchant(self, merchant).await
    }

    async fn merchant_info(&self, merchant_account_info: &str, secret_key: &str) -> Result<Value, Error> {
        Self::merchant_info(self, merchant_account_info, secret_key).await
    }

    async fn merchant_balance(&self, to_date: Option<&str>) -> Result<Value, Error> {
        Self::merchant_balance(self, to_date).await
    }
}
