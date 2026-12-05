use serde_json::{Map, Value};

use crate::Error;
use crate::domain::validate::{CURRENCY_KEY, invalid, is_match};

/// Currency rates returned by WayForPay.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrencyRates {
    rates_date: i64,
    rates: Map<String, Value>,
}

impl CurrencyRates {
    /// Builds the currency rates, validating every field as PHP's constructor does.
    pub fn new(rates_date: i64, rates: Map<String, Value>) -> Result<Self, Error> {
        if rates_date <= 0 {
            return Err(invalid("Rates date must be a positive unix timestamp"));
        }
        for (currency, rate) in &rates {
            if !is_match(&CURRENCY_KEY, currency) {
                return Err(invalid("Currency rate key must be a 3-letter uppercase code"));
            }
            if !is_finite_non_negative_float(rate) {
                return Err(invalid("Currency rate value must be a finite non-negative float"));
            }
        }
        Ok(Self { rates_date, rates })
    }

    /// The rates date.
    pub fn rates_date(&self) -> i64 {
        self.rates_date
    }

    /// The rates.
    pub fn rates(&self) -> &Map<String, Value> {
        &self.rates
    }
}

// PHP `json_decode` turns integers beyond `i64` into floats; serde_json keeps them as `u64`, so they count as floats.
fn is_finite_non_negative_float(rate: &Value) -> bool {
    let Value::Number(number) = rate else { return false };
    if number.is_f64() {
        return number.as_f64().is_some_and(|rate| rate.is_finite() && rate >= 0.0);
    }
    number.as_u64().is_some_and(|rate| rate > i64::MAX as u64)
}
