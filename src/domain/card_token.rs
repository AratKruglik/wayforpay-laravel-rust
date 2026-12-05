use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::validate::{CARD_TOKEN, invalid, is_blank, is_match};

/// PHP `CardToken`. `Debug` masks the token like `__debugInfo`.
#[derive(Clone, PartialEq)]
pub struct CardToken {
    rec_token: String,
}

impl CardToken {
    const MAX_LENGTH: usize = 255;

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

    pub fn rec_token(&self) -> &str {
        &self.rec_token
    }

    pub fn to_array(&self) -> Value {
        json!({"recToken": self.rec_token})
    }

    fn masked(&self) -> String {
        let length = self.rec_token.len();
        if length <= 10 {
            return "*".repeat(length);
        }
        format!(
            "{}{}{}",
            &self.rec_token[..6],
            "*".repeat(length - 10),
            &self.rec_token[length - 4..]
        )
    }
}

impl fmt::Debug for CardToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CardToken").field("rec_token", &self.masked()).finish()
    }
}
