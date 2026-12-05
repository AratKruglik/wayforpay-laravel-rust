use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::validate::{self, invalid, is_blank};
use crate::domain::{CompensationAccount, object_without_nulls};

/// Constructor arguments of [`AccountTransfer`].
#[derive(Clone, Default)]
pub struct AccountTransferInit {
    /// The order reference.
    pub order_reference: String,
    /// The amount.
    pub amount: f64,
    /// The currency.
    pub currency: String,
    /// The IBAN.
    pub iban: String,
    /// The OKPO.
    pub okpo: String,
    /// The account name.
    pub account_name: String,
    /// The description, if set.
    pub description: Option<String>,
    /// The service url, if set.
    pub service_url: Option<String>,
    /// The recipient last name, if set.
    pub recipient_last_name: Option<String>,
    /// The recipient phone, if set.
    pub recipient_phone: Option<String>,
    /// The recipient email, if set.
    pub recipient_email: Option<String>,
}

impl fmt::Debug for AccountTransferInit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountTransferInit")
            .field("order_reference", &self.order_reference)
            .field("amount", &self.amount)
            .field("currency", &self.currency)
            .field("iban", &CompensationAccount::mask_iban(&self.iban))
            .field("okpo", &CompensationAccount::mask_okpo(&self.okpo))
            .field("account_name", &self.account_name)
            .field("description", &self.description)
            .field("service_url", &self.service_url)
            .field("recipient_last_name", &self.recipient_last_name)
            .field("recipient_phone", &self.recipient_phone)
            .field("recipient_email", &self.recipient_email)
            .finish()
    }
}

/// An account transfer. `Debug` masks the IBAN and OKPO.
#[derive(Clone, PartialEq)]
pub struct AccountTransfer {
    order_reference: String,
    amount: f64,
    currency: String,
    iban: String,
    okpo: String,
    account_name: String,
    description: Option<String>,
    service_url: Option<String>,
    recipient_last_name: Option<String>,
    recipient_phone: Option<String>,
    recipient_email: Option<String>,
}

impl AccountTransfer {
    /// Builds the account transfer, validating every field as PHP's constructor does.
    pub fn new(init: AccountTransferInit) -> Result<Self, Error> {
        validate::validate_order_reference(&init.order_reference)?;
        if init.amount <= 0.0 {
            return Err(invalid("Amount must be greater than 0"));
        }
        if init.currency != "UAH" {
            return Err(invalid("P2P_ACCOUNT transfers only support UAH currency"));
        }
        CompensationAccount::validate_iban(&init.iban)?;
        CompensationAccount::validate_okpo(&init.okpo)?;
        if is_blank(&init.account_name) {
            return Err(invalid("Account name cannot be empty"));
        }
        if let Some(service_url) = &init.service_url {
            validate::validate_url(service_url, "Service URL")?;
        }
        if init
            .recipient_email
            .as_deref()
            .is_some_and(|email| !crate::php::filter_validate_email(email))
        {
            return Err(invalid("Invalid recipient email format"));
        }
        Ok(Self {
            order_reference: init.order_reference,
            amount: init.amount,
            currency: init.currency,
            iban: init.iban,
            okpo: init.okpo,
            account_name: init.account_name,
            description: init.description,
            service_url: init.service_url,
            recipient_last_name: init.recipient_last_name,
            recipient_phone: init.recipient_phone,
            recipient_email: init.recipient_email,
        })
    }

    /// The order reference.
    pub fn order_reference(&self) -> &str {
        &self.order_reference
    }

    /// The amount.
    pub fn amount(&self) -> f64 {
        self.amount
    }

    /// The currency.
    pub fn currency(&self) -> &str {
        &self.currency
    }

    /// The IBAN.
    pub fn iban(&self) -> &str {
        &self.iban
    }

    /// The OKPO.
    pub fn okpo(&self) -> &str {
        &self.okpo
    }

    /// The account name.
    pub fn account_name(&self) -> &str {
        &self.account_name
    }

    /// The description, if set.
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The service url, if set.
    pub fn service_url(&self) -> Option<&str> {
        self.service_url.as_deref()
    }

    /// The recipient last name, if set.
    pub fn recipient_last_name(&self) -> Option<&str> {
        self.recipient_last_name.as_deref()
    }

    /// The recipient phone, if set.
    pub fn recipient_phone(&self) -> Option<&str> {
        self.recipient_phone.as_deref()
    }

    /// The recipient email, if set.
    pub fn recipient_email(&self) -> Option<&str> {
        self.recipient_email.as_deref()
    }

    /// The JSON object PHP's `toArray` returns.
    pub fn to_value(&self) -> Value {
        Value::Object(object_without_nulls([
            ("orderReference", json!(self.order_reference)),
            ("amount", json!(self.amount)),
            ("currency", json!(self.currency)),
            ("iban", json!(self.iban)),
            ("okpo", json!(self.okpo)),
            ("accountName", json!(self.account_name)),
            ("description", json!(self.description)),
            ("serviceUrl", json!(self.service_url)),
            ("recipientLastName", json!(self.recipient_last_name)),
            ("recipientPhone", json!(self.recipient_phone)),
            ("recipientEmail", json!(self.recipient_email)),
        ]))
    }
}

impl fmt::Debug for AccountTransfer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountTransfer")
            .field("order_reference", &self.order_reference)
            .field("amount", &self.amount)
            .field("currency", &self.currency)
            .field("iban", &CompensationAccount::mask_iban(&self.iban))
            .field("okpo", &CompensationAccount::mask_okpo(&self.okpo))
            .field("account_name", &self.account_name)
            .field("description", &self.description)
            .field("service_url", &self.service_url)
            .field("recipient_last_name", &self.recipient_last_name)
            .field("recipient_phone", &self.recipient_phone)
            .field("recipient_email", &self.recipient_email)
            .finish()
    }
}
