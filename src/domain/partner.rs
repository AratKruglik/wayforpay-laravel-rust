use std::fmt;

use serde_json::{Value, json};

use crate::Error;
use crate::domain::validate::{self, invalid, is_blank, mask_token};
use crate::domain::{CompensationAccount, CompensationCard, object_without_nulls, union};

/// Constructor arguments of [`Partner`].
#[derive(Clone, Default)]
pub struct PartnerInit {
    /// The partner code.
    pub partner_code: String,
    /// The partner's site.
    pub site: String,
    /// The phone.
    pub phone: String,
    /// The email.
    pub email: String,
    /// The description, if set.
    pub description: Option<String>,
    /// The compensation card, if set.
    pub compensation_card: Option<CompensationCard>,
    /// The compensation account, if set.
    pub compensation_account: Option<CompensationAccount>,
    /// The compensation card token, if set.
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

/// An MMS partner.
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
    /// Builds the partner, validating every field as PHP's constructor does.
    pub fn new(init: PartnerInit) -> Result<Self, Error> {
        if is_blank(&init.partner_code) {
            return Err(invalid("Partner code cannot be empty"));
        }
        validate::validate_url(&init.site, "Site")?;
        validate::validate_phone(&init.phone)?;
        validate::validate_email(&init.email)?;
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

    /// The partner code.
    pub fn partner_code(&self) -> &str {
        &self.partner_code
    }

    /// The partner's site.
    pub fn site(&self) -> &str {
        &self.site
    }

    /// The phone.
    pub fn phone(&self) -> &str {
        &self.phone
    }

    /// The email.
    pub fn email(&self) -> &str {
        &self.email
    }

    /// The description, if set.
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The compensation card, if set.
    pub fn compensation_card(&self) -> Option<&CompensationCard> {
        self.compensation_card.as_ref()
    }

    /// The compensation account, if set.
    pub fn compensation_account(&self) -> Option<&CompensationAccount> {
        self.compensation_account.as_ref()
    }

    /// The compensation card token, if set.
    pub fn compensation_card_token(&self) -> Option<&str> {
        self.compensation_card_token.as_deref()
    }

    /// The JSON object PHP's `toArray` returns.
    pub fn to_value(&self) -> Value {
        let mut data = object_without_nulls([
            ("partnerCode", json!(self.partner_code)),
            ("site", json!(self.site)),
            ("phone", json!(self.phone)),
            ("email", json!(self.email)),
            ("description", json!(self.description)),
            ("compensationCardToken", json!(self.compensation_card_token)),
        ]);
        if let Some(card) = &self.compensation_card {
            union(&mut data, card.to_value());
        }
        if let Some(account) = &self.compensation_account {
            union(&mut data, account.to_value());
        }
        Value::Object(data)
    }
}
