//! Browser form payloads: purchase, hold and verify.

use std::convert::Infallible;

use serde_json::{Map, Value, json};

use super::WayForPayService;
use crate::Error;
use crate::domain::Transaction;
use crate::domain::validate::{assert_valid_currency, assert_valid_order_reference};
use crate::php;

const PAY_FORM_URL: &str = "https://secure.wayforpay.com/pay";
const VERIFY_FORM_URL: &str = "https://secure.wayforpay.com/verify";
const PURCHASE_TIMEOUT: i64 = 49000;
const DEFAULT_PAYMENT_SYSTEM: &str = "card";
const TRANSACTION_TYPE_AUTH: &str = "AUTH";
const DEFAULT_VERIFY_CURRENCY: &str = "UAH";

impl WayForPayService {
    pub fn purchase(
        &self,
        transaction: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<String, Error> {
        let form_data = self.get_purchase_form_data(transaction, return_url, service_url)?;
        Ok(generate_auto_submit_form(as_map(&form_data), PAY_FORM_URL))
    }

    pub fn get_purchase_form_data(
        &self,
        transaction: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        self.build_purchase_form_data(transaction, return_url, service_url, false)
            .map(Value::Object)
    }

    pub fn hold(
        &self,
        transaction: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<String, Error> {
        let form_data = self.get_hold_form_data(transaction, return_url, service_url)?;
        Ok(generate_auto_submit_form(as_map(&form_data), PAY_FORM_URL))
    }

    pub fn get_hold_form_data(
        &self,
        transaction: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        let mut payload = self.build_purchase_form_data(transaction, return_url, service_url, true)?;
        payload.insert("merchantTransactionType".into(), json!(TRANSACTION_TYPE_AUTH));
        Ok(Value::Object(payload))
    }

    fn build_purchase_form_data(
        &self,
        transaction: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
        is_hold: bool,
    ) -> Result<Map<String, Value>, Error> {
        let mut payload = self.prepare_transaction_data(transaction, is_hold)?;
        let signature = self.signature.generate_for_purchase(&payload);

        payload.insert("merchantAuthType".into(), json!("SimpleSignature"));
        payload.insert("merchantSignature".into(), json!(signature));
        payload.insert("orderTimeout".into(), json!(PURCHASE_TIMEOUT));
        payload.insert("defaultPaymentSystem".into(), json!(DEFAULT_PAYMENT_SYSTEM));

        if let Some(client) = transaction.client()
            && let Value::Object(fields) = client.to_array()
        {
            payload.extend(fields);
        }

        // PHP `if ($returnUrl)`: the empty string and "0" are falsy and skip validation.
        if let Some(url) = return_url.filter(|url| is_php_truthy(url)) {
            payload.insert("returnUrl".into(), json!(self.validate_url(url, "returnUrl")?));
        }
        if let Some(url) = service_url.filter(|url| is_php_truthy(url)) {
            payload.insert("serviceUrl".into(), json!(self.validate_url(url, "serviceUrl")?));
        }

        Ok(payload)
    }

    /// `currency: None` means PHP's default `"UAH"`.
    pub fn get_verify_form_data(
        &self,
        order_reference: &str,
        return_url: &str,
        service_url: Option<&str>,
        currency: Option<&str>,
    ) -> Result<Value, Error> {
        let currency = currency.unwrap_or(DEFAULT_VERIFY_CURRENCY);
        assert_valid_order_reference(order_reference)?;
        assert_valid_currency(currency)?;

        let mut data = Map::new();
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("merchantDomainName".into(), json!(self.merchant_domain));
        data.insert("apiVersion".into(), json!(1));
        data.insert("orderReference".into(), json!(order_reference));
        data.insert("amount".into(), json!(0));
        data.insert("currency".into(), json!(currency));
        data.insert("paymentSystem".into(), json!("lookupCard"));
        data.insert("returnUrl".into(), json!(self.validate_url(return_url, "returnUrl")?));

        if let Some(url) = service_url {
            data.insert("serviceUrl".into(), json!(self.validate_url(url, "serviceUrl")?));
        }

        let signature = self.signature.generate_for_verify(&data);
        data.insert("merchantSignature".into(), json!(signature));

        Ok(Value::Object(data))
    }

    pub fn verify(
        &self,
        order_reference: &str,
        return_url: &str,
        service_url: Option<&str>,
        currency: Option<&str>,
    ) -> Result<String, Error> {
        let form_data = self.get_verify_form_data(order_reference, return_url, service_url, currency)?;
        Ok(generate_auto_submit_form(as_map(&form_data), VERIFY_FORM_URL))
    }

    #[deprecated(
        note = "never functioned: `/verify` is a browser form-POST endpoint; use verify() or get_verify_form_data()"
    )]
    pub fn verify_card(&self, _order_reference: &str, _currency: Option<&str>) -> Result<Infallible, Error> {
        Err(Error::Logic(
            "verifyCard() cannot work: POST /verify is a browser form endpoint and returns no \"url\". \
             Use getVerifyFormData($orderReference, $returnUrl, $serviceUrl) and submit it as an HTML form."
                .to_string(),
        ))
    }
}

fn is_php_truthy(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

fn as_map(form_data: &Value) -> &Map<String, Value> {
    form_data.as_object().expect("form data is always an object")
}

fn hidden_input(name: &str, value: &Value) -> String {
    format!(
        "<input type=\"hidden\" name=\"{name}\" value=\"{}\" />\n",
        php::htmlspecialchars(&php::to_php_string(value))
    )
}

fn generate_auto_submit_form(form_data: &Map<String, Value>, action_url: &str) -> String {
    let mut inputs = String::new();
    for (key, value) in form_data {
        match value {
            Value::Array(items) => {
                for item in items {
                    inputs.push_str(&hidden_input(&format!("{key}[]"), item));
                }
            }
            value => inputs.push_str(&hidden_input(key, value)),
        }
    }

    format!(
        r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <title>Redirecting to payment...</title>
</head>
<body>
    <form id="wayforpay_form" method="POST" action="{action_url}" accept-charset="utf-8">
        {inputs}
    </form>
    <script type="text/javascript">
        document.getElementById('wayforpay_form').submit();
    </script>
</body>
</html>"#
    )
}
