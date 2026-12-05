//! `getCurrencyRates` and its private helpers. Parsed locally, not through `parse_response`, because the response
//! uses upper-case keys (ADR 0010).

use laravel::http::client::Response;
use serde_json::{Map, Value, json};

use super::{BASE_URL, WayForPayService};
use crate::Error;
use crate::domain::CurrencyRates;
use crate::enums::ReasonCode;
use crate::http::post_json;
use crate::php;

const REASON_CODE_OK: i64 = 1100;

impl WayForPayService {
    pub async fn get_currency_rates(&self, order_date: i64, currency: Option<&str>) -> Result<CurrencyRates, Error> {
        let currency = validate_currency_rates_input(order_date, currency)?;

        let mut data = Map::new();
        data.insert("transactionType".into(), json!("CURRENCY_RATES"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("apiVersion".into(), json!(1));
        data.insert("orderDate".into(), json!(order_date));
        if let Some(currency) = &currency {
            data.insert("currency".into(), json!(currency));
        }
        let signature = self.signature.generate_for_currency_rates(&data);
        data.insert("merchantSignature".into(), json!(signature));

        let response = post_json(BASE_URL, &Value::Object(data), self.timeout).await?;
        build_currency_rates(parse_currency_rates_response(&response)?, currency.as_deref())
    }
}

fn validate_currency_rates_input(order_date: i64, currency: Option<&str>) -> Result<Option<String>, Error> {
    if order_date <= 0 {
        return Err(Error::InvalidArgument(
            "orderDate must be a positive unix timestamp".into(),
        ));
    }
    match currency {
        Some(code) if !(code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_alphabetic())) => {
            Err(Error::InvalidArgument("Currency must be a 3-letter code".into()))
        }
        _ => Ok(currency.map(str::to_ascii_uppercase)),
    }
}

fn first_present<'a>(json: &'a Value, keys: [&str; 2]) -> Option<&'a Value> {
    keys.iter()
        .filter_map(|key| json.get(key))
        .find(|value| !value.is_null())
}

fn parse_currency_rates_response(response: &Response) -> Result<Value, Error> {
    let status_and_body = || json!({"status": response.status().as_u16(), "body": response.text()});

    if response.failed() {
        return Err(Error::WayForPay {
            message: "API request failed".into(),
            reason_code: None,
            response_data: status_and_body(),
            source: None,
        });
    }

    let json = match response.json::<Value>() {
        Ok(json @ (Value::Object(_) | Value::Array(_))) => json,
        _ => {
            return Err(Error::WayForPay {
                message: "Malformed currency rates response".into(),
                reason_code: None,
                response_data: status_and_body(),
                source: out_of_range_number_cause(&response.text()),
            });
        }
    };

    let raw_code = first_present(&json, ["REASONCODE", "reasonCode"]);
    if raw_code.is_none_or(|code| php::to_php_int(code) != REASON_CODE_OK) {
        let message = match first_present(&json, ["REASON", "reason"]) {
            Some(Value::String(reason)) if !reason.is_empty() => reason.clone(),
            _ => "Currency rates request failed".into(),
        };
        return Err(Error::WayForPay {
            message,
            reason_code: raw_code.and_then(|code| ReasonCode::try_from_i64(php::to_php_int(code))),
            response_data: json,
            source: None,
        });
    }

    Ok(json)
}

/// PHP decodes `1e400` to INF, which `CurrencyRates` then rejects with an `InvalidArgumentException` that becomes the
/// previous exception. serde_json fails on such a number instead, so that failure stands in for the INF rate.
fn out_of_range_number_cause(body: &str) -> Option<Box<dyn std::error::Error + Send + Sync>> {
    let failure = serde_json::from_str::<Value>(body).err()?;
    let out_of_range = failure.to_string().starts_with("number out of range");
    out_of_range.then(|| {
        Box::from(Error::InvalidArgument(
            "Currency rate value must be a finite non-negative float".into(),
        ))
    })
}

fn build_currency_rates(json: Value, currency: Option<&str>) -> Result<CurrencyRates, Error> {
    let rates_date = json
        .get("RATESDATE")
        .filter(|raw| php::is_numeric(raw))
        .map(php::to_php_int)
        .filter(|date| *date > 0);
    let Some(rates_date) = rates_date else {
        return Err(Error::WayForPay {
            message: "Missing or invalid RATESDATE in currency rates response".into(),
            reason_code: Some(ReasonCode::Ok),
            response_data: json,
            source: None,
        });
    };

    let mut rates = normalize_currency_rates(json.get("RATES"), &json)?;
    if let Some(currency) = currency {
        rates = rates
            .remove(currency)
            .map(|rate| Map::from_iter([(currency.to_string(), rate)]))
            .unwrap_or_default();
    }

    CurrencyRates::new(rates_date, rates).map_err(|invalid| Error::WayForPay {
        message: "Malformed currency rates response".into(),
        reason_code: None,
        response_data: json,
        source: Some(Box::new(invalid)),
    })
}

fn normalize_currency_rates(raw_rates: Option<&Value>, json: &Value) -> Result<Map<String, Value>, Error> {
    let entries: Vec<(String, &Value)> = match raw_rates {
        None | Some(Value::Null) => return Ok(Map::new()),
        Some(Value::Object(rates)) => rates.iter().map(|(code, rate)| (code.clone(), rate)).collect(),
        Some(Value::Array(rates)) => rates
            .iter()
            .enumerate()
            .map(|(index, rate)| (index.to_string(), rate))
            .collect(),
        Some(_) => return Err(invalid_rates(json)),
    };

    let mut rates = Map::new();
    for (code, rate) in entries {
        let Value::Number(rate) = rate else {
            return Err(invalid_rates(json));
        };
        rates.insert(code.to_ascii_uppercase(), json!(rate.as_f64()));
    }
    Ok(rates)
}

fn invalid_rates(json: &Value) -> Error {
    Error::WayForPay {
        message: "Invalid RATES in currency rates response".into(),
        reason_code: None,
        response_data: json.clone(),
        source: None,
    }
}
