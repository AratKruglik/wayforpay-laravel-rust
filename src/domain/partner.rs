use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::validate::{self, invalid, is_blank, mask_token};
use crate::domain::{CompensationAccount, CompensationCard, object_without_nulls, union};

/// Constructor arguments of [`Partner`].
#[derive(Clone, Default)]
pub struct PartnerInit {
    pub partner_code: String,
    pub site: String,
    pub phone: String,
    pub email: String,
    pub description: Option<String>,
    pub compensation_card: Option<CompensationCard>,
    pub compensation_account: Option<CompensationAccount>,
    pub compensation_card_token: Option<String>,
}

impl fmt::Debug for PartnerInit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PartnerInit")
            .field("partner_code", &self.partner_code)
            .field("site", &self.site)
            .field("phone", &self.phone)
            .field("email", &self.email)
            .field("description", &self.description)
            .field("compensation_card", &self.compensation_card)
            .field("compensation_account", &self.compensation_account)
            .field(
                "compensation_card_token",
                &self.compensation_card_token.as_deref().map(mask_token),
            )
            .finish()
    }
}

impl fmt::Debug for Partner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Partner")
            .field("partner_code", &self.partner_code)
            .field("site", &self.site)
            .field("phone", &self.phone)
            .field("email", &self.email)
            .field("description", &self.description)
            .field("compensation_card", &self.compensation_card)
            .field("compensation_account", &self.compensation_account)
            .field(
                "compensation_card_token",
                &self.compensation_card_token.as_deref().map(mask_token),
            )
            .finish()
    }
}

/// PHP `Partner`.
#[derive(Clone, PartialEq)]
pub struct Partner {
    partner_code: String,
    site: String,
    phone: String,
    email: String,
    description: Option<String>,
    compensation_card: Option<CompensationCard>,
    compensation_account: Option<CompensationAccount>,
    compensation_card_token: Option<String>,
}

impl Partner {
    pub fn new(init: PartnerInit) -> Result<Self, Error> {
        if is_blank(&init.partner_code) {
            return Err(invalid("Partner code cannot be empty"));
        }
        validate::assert_valid_url(&init.site, "Site")?;
        validate::assert_valid_phone(&init.phone)?;
        validate::assert_valid_email(&init.email)?;
        Ok(Self {
            partner_code: init.partner_code,
            site: init.site,
            phone: init.phone,
            email: init.email,
            description: init.description,
            compensation_card: init.compensation_card,
            compensation_account: init.compensation_account,
            compensation_card_token: init.compensation_card_token,
        })
    }

    pub fn partner_code(&self) -> &str {
        &self.partner_code
    }

    pub fn site(&self) -> &str {
        &self.site
    }

    pub fn phone(&self) -> &str {
        &self.phone
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn compensation_card(&self) -> Option<&CompensationCard> {
        self.compensation_card.as_ref()
    }

    pub fn compensation_account(&self) -> Option<&CompensationAccount> {
        self.compensation_account.as_ref()
    }

    pub fn compensation_card_token(&self) -> Option<&str> {
        self.compensation_card_token.as_deref()
    }

    pub fn to_array(&self) -> Value {
        let mut data = object_without_nulls([
            ("partnerCode", json!(self.partner_code)),
            ("site", json!(self.site)),
            ("phone", json!(self.phone)),
            ("email", json!(self.email)),
            ("description", json!(self.description)),
            ("compensationCardToken", json!(self.compensation_card_token)),
        ]);
        if let Some(card) = &self.compensation_card {
            union(&mut data, card.to_array());
        }
        if let Some(account) = &self.compensation_account {
            union(&mut data, account.to_array());
        }
        Value::Object(data)
    }
}
