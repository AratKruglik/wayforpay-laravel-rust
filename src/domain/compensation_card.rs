use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::object_without_nulls;
use crate::domain::validate::{self, mask_card_number, strip_non_digits};

/// Constructor arguments of [`CompensationCard`].
#[derive(Clone, Default)]
pub struct CompensationCardInit {
    pub card_number: String,
    pub exp_month: Option<String>,
    pub exp_year: Option<String>,
    pub cvv: Option<String>,
    pub holder_name: Option<String>,
}

impl fmt::Debug for CompensationCardInit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompensationCardInit")
            .field("card_number", &mask_card_number(&strip_non_digits(&self.card_number)))
            .field("exp_month", &self.exp_month)
            .field("exp_year", &self.exp_year)
            .field("cvv", &self.cvv.as_ref().map(|_| "***"))
            .field("holder_name", &self.holder_name)
            .finish()
    }
}

/// PHP `CompensationCard`. `Debug` masks the number and the CVV like `__debugInfo`.
#[derive(Clone, PartialEq)]
pub struct CompensationCard {
    card_number: String,
    clean_card_number: String,
    exp_month: Option<String>,
    exp_year: Option<String>,
    cvv: Option<String>,
    holder_name: Option<String>,
}

impl CompensationCard {
    pub fn new(init: CompensationCardInit) -> Result<Self, Error> {
        let clean_card_number = strip_non_digits(&init.card_number);
        validate::assert_valid_card_number(&clean_card_number)?;
        if let Some(exp_month) = &init.exp_month {
            validate::assert_valid_exp_month(exp_month)?;
        }
        if let Some(exp_year) = &init.exp_year {
            validate::assert_valid_exp_year(exp_year)?;
        }
        if let Some(cvv) = &init.cvv {
            validate::assert_valid_cvv(cvv)?;
        }
        if let Some(holder_name) = &init.holder_name {
            validate::assert_valid_holder_name(holder_name)?;
        }
        Ok(Self {
            card_number: init.card_number,
            clean_card_number,
            exp_month: init.exp_month,
            exp_year: init.exp_year,
            cvv: init.cvv,
            holder_name: init.holder_name,
        })
    }

    pub fn card_number(&self) -> &str {
        &self.card_number
    }

    pub fn exp_month(&self) -> Option<&str> {
        self.exp_month.as_deref()
    }

    pub fn exp_year(&self) -> Option<&str> {
        self.exp_year.as_deref()
    }

    pub fn cvv(&self) -> Option<&str> {
        self.cvv.as_deref()
    }

    pub fn holder_name(&self) -> Option<&str> {
        self.holder_name.as_deref()
    }

    pub fn to_array(&self) -> Value {
        Value::Object(object_without_nulls([
            ("compensationCardNumber", json!(self.clean_card_number)),
            ("compensationCardExpMonth", json!(self.exp_month)),
            ("compensationCardExpYear", json!(self.exp_year)),
            ("compensationCardCvv", json!(self.cvv)),
            ("compensationCardHolder", json!(self.holder_name)),
        ]))
    }
}

impl fmt::Debug for CompensationCard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompensationCard")
            .field("card_number", &mask_card_number(&self.clean_card_number))
            .field("exp_month", &self.exp_month)
            .field("exp_year", &self.exp_year)
            .field("cvv", &self.cvv.as_ref().map(|_| "***"))
            .field("holder_name", &self.holder_name)
            .finish()
    }
}
