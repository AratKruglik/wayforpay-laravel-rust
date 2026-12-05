use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::object_without_nulls;
use crate::domain::validate::{self, mask_card_number, strip_non_digits};

/// A payment card. `Debug` masks the number and the CVV.
#[derive(Clone, PartialEq)]
pub struct Card {
    card_number: String,
    clean_card_number: String,
    exp_month: String,
    exp_year: String,
    cvv: String,
    holder_name: Option<String>,
}

impl Card {
    /// Builds the card, validating every field as PHP's constructor does.
    pub fn new(
        card_number: impl Into<String>,
        exp_month: impl Into<String>,
        exp_year: impl Into<String>,
        cvv: impl Into<String>,
        holder_name: Option<String>,
    ) -> Result<Self, Error> {
        let card_number = card_number.into();
        let clean_card_number = strip_non_digits(&card_number);
        let card = Self {
            card_number,
            clean_card_number,
            exp_month: exp_month.into(),
            exp_year: exp_year.into(),
            cvv: cvv.into(),
            holder_name,
        };
        validate::validate_card_number(&card.clean_card_number)?;
        validate::validate_exp_month(&card.exp_month)?;
        validate::validate_exp_year(&card.exp_year)?;
        validate::validate_cvv(&card.cvv)?;
        if let Some(holder_name) = &card.holder_name {
            validate::validate_holder_name(holder_name)?;
        }
        Ok(card)
    }

    /// Luhn check; a byte that is not an ASCII digit counts as 0, like PHP's `(int) $number[$i]`.
    pub fn is_valid_luhn(number: &str) -> bool {
        let sum: u32 = number
            .bytes()
            .rev()
            .enumerate()
            .map(|(index, byte)| {
                let digit = if byte.is_ascii_digit() {
                    u32::from(byte - b'0')
                } else {
                    0
                };
                if index % 2 == 1 {
                    let doubled = digit * 2;
                    if doubled > 9 { doubled - 9 } else { doubled }
                } else {
                    digit
                }
            })
            .sum();
        sum.is_multiple_of(10)
    }

    /// The card number.
    pub fn card_number(&self) -> &str {
        &self.card_number
    }

    /// The expiry month.
    pub fn exp_month(&self) -> &str {
        &self.exp_month
    }

    /// The expiry year.
    pub fn exp_year(&self) -> &str {
        &self.exp_year
    }

    /// The CVV.
    pub fn cvv(&self) -> &str {
        &self.cvv
    }

    /// The holder name, if set.
    pub fn holder_name(&self) -> Option<&str> {
        self.holder_name.as_deref()
    }

    /// The JSON object PHP's `toArray` returns.
    pub fn to_value(&self) -> Value {
        Value::Object(object_without_nulls([
            ("card", json!(self.clean_card_number)),
            ("expMonth", json!(self.exp_month)),
            ("expYear", json!(self.exp_year)),
            ("cardCvv", json!(self.cvv)),
            ("cardHolder", json!(self.holder_name)),
        ]))
    }
}

impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Card")
            .field("card_number", &mask_card_number(&self.clean_card_number))
            .field("exp_month", &self.exp_month)
            .field("exp_year", &self.exp_year)
            .field("cvv", &"***")
            .field("holder_name", &self.holder_name)
            .finish()
    }
}
