use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::object_without_nulls;
use crate::domain::validate::{IBAN, MFO, OKPO, invalid, is_blank, is_match};

/// PHP `CompensationAccount`. `Debug` masks IBAN and OKPO like `__debugInfo`.
#[derive(Clone, PartialEq)]
pub struct CompensationAccount {
    iban: String,
    okpo: String,
    name: String,
    mfo: Option<String>,
}

impl CompensationAccount {
    pub fn new(
        iban: impl Into<String>,
        okpo: impl Into<String>,
        name: impl Into<String>,
        mfo: Option<String>,
    ) -> Result<Self, Error> {
        let (iban, okpo, name) = (iban.into(), okpo.into(), name.into());
        Self::validate_iban(&iban)?;
        Self::validate_okpo(&okpo)?;
        if is_blank(&name) {
            return Err(invalid("Account name cannot be empty"));
        }
        if mfo.as_deref().is_some_and(|mfo| !is_match(&MFO, mfo)) {
            return Err(invalid("MFO must be 6 digits"));
        }
        Ok(Self { iban, okpo, name, mfo })
    }

    pub fn validate_iban(iban: &str) -> Result<(), Error> {
        let cleaned = iban.to_ascii_uppercase().replace(' ', "");
        if !is_match(&IBAN, &cleaned) {
            return Err(invalid("Invalid IBAN format"));
        }
        let bytes = cleaned.as_bytes();
        let rearranged = [&bytes[4..], &bytes[..4]].concat();
        if mod97(&rearranged) != 1 {
            return Err(invalid("Invalid IBAN checksum"));
        }
        Ok(())
    }

    pub fn validate_okpo(okpo: &str) -> Result<(), Error> {
        if is_match(&OKPO, okpo) {
            return Ok(());
        }
        Err(invalid("OKPO must be 8, 10, or 14 digits"))
    }

    pub fn mask_iban(iban: &str) -> String {
        let bytes = iban.as_bytes();
        let head = &bytes[..bytes.len().min(4)];
        let tail = &bytes[bytes.len().saturating_sub(4)..];
        format!(
            "{}{}{}",
            String::from_utf8_lossy(head),
            "*".repeat(bytes.len().saturating_sub(8)),
            String::from_utf8_lossy(tail)
        )
    }

    pub fn mask_okpo(okpo: &str) -> String {
        let bytes = okpo.as_bytes();
        format!(
            "{}{}",
            "*".repeat(bytes.len().saturating_sub(2)),
            String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(2)..])
        )
    }

    pub fn iban(&self) -> &str {
        &self.iban
    }

    pub fn okpo(&self) -> &str {
        &self.okpo
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn mfo(&self) -> Option<&str> {
        self.mfo.as_deref()
    }

    pub fn to_array(&self) -> Value {
        Value::Object(object_without_nulls([
            ("compensationAccountIban", json!(self.iban)),
            ("compensationAccountMfo", json!(self.mfo)),
            ("compensationAccountOkpo", json!(self.okpo)),
            ("compensationAccountName", json!(self.name)),
        ]))
    }
}

/// PHP's `bcmod97` after `strtr` turned letters into two digits: a byte that is neither a digit nor a letter, such
/// as the trailing "\n" that the format regex lets through, is `(int) "\n"` = 0 and still shifts one decimal place.
fn mod97(rearranged: &[u8]) -> u32 {
    rearranged.iter().fold(0, |remainder, &byte| match byte {
        b'0'..=b'9' => (remainder * 10 + u32::from(byte - b'0')) % 97,
        b'A'..=b'Z' => (remainder * 100 + 10 + u32::from(byte - b'A')) % 97,
        _ => remainder * 10 % 97,
    })
}

impl fmt::Debug for CompensationAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompensationAccount")
            .field("iban", &Self::mask_iban(&self.iban))
            .field("okpo", &Self::mask_okpo(&self.okpo))
            .field("name", &self.name)
            .field("mfo", &self.mfo)
            .finish()
    }
}
