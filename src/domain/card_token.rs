use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::validate::{CARD_TOKEN, invalid, is_blank, is_match, mask_token};

/// A saved card token. `Debug` masks the token.
#[derive(Clone, PartialEq)]
pub struct CardToken {
    rec_token: String,
}

impl CardToken {
    const MAX_LENGTH: usize = 255;

    /// Builds the card token, validating every field as PHP's constructor does.
    pub fn new(rec_token: impl Into<String>) -> Result<Self, Error> {
        let rec_token = rec_token.into();
        if is_blank(&rec_token) {
            return Err(invalid("Card token cannot be empty"));
        }
        if rec_token.len() > Self::MAX_LENGTH {
            return Err(invalid("Card token cannot exceed 255 characters"));
        }
        if !is_match(&CARD_TOKEN, &rec_token) {
            return Err(invalid("Card token contains invalid characters"));
        }
        Ok(Self { rec_token })
    }

    /// The recurring token.
    pub fn rec_token(&self) -> &str {
        &self.rec_token
    }

    /// The JSON object PHP's `toArray` returns.
    pub fn to_value(&self) -> Value {
        json!({"recToken": self.rec_token})
    }
}

impl fmt::Debug for CardToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CardToken")
            .field("rec_token", &mask_token(&self.rec_token))
            .finish()
    }
}
