use serde_json::{Value, json};

use crate::Error;
use crate::domain::object_without_nulls;
use crate::domain::validate::{self, COUNTRY, invalid, is_match};

/// Constructor arguments of [`Client`].
#[derive(Debug, Clone, Default)]
pub struct ClientInit {
    /// The name first, if set.
    pub name_first: Option<String>,
    /// The name last, if set.
    pub name_last: Option<String>,
    /// The email, if set.
    pub email: Option<String>,
    /// The phone, if set.
    pub phone: Option<String>,
    /// The address, if set.
    pub address: Option<String>,
    /// The city, if set.
    pub city: Option<String>,
    /// The country, if set.
    pub country: Option<String>,
}

/// The customer of a transaction.
#[derive(Debug, Clone, PartialEq)]
pub struct Client {
    name_first: Option<String>,
    name_last: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    city: Option<String>,
    country: Option<String>,
}

impl Client {
    /// Builds the client, validating every field as PHP's constructor does.
    pub fn new(init: ClientInit) -> Result<Self, Error> {
        if let Some(email) = &init.email {
            validate::validate_email(email)?;
        }
        if let Some(phone) = &init.phone {
            validate::validate_phone(phone)?;
        }
        validate_string_length(init.name_first.as_deref(), "First name", 100)?;
        validate_string_length(init.name_last.as_deref(), "Last name", 100)?;
        if init
            .country
            .as_deref()
            .is_some_and(|country| !is_match(&COUNTRY, country))
        {
            return Err(invalid("Country must be a 2-3 letter ISO code"));
        }
        Ok(Self {
            name_first: init.name_first,
            name_last: init.name_last,
            email: init.email,
            phone: init.phone,
            address: init.address,
            city: init.city,
            country: init.country,
        })
    }

    /// The name first, if set.
    pub fn name_first(&self) -> Option<&str> {
        self.name_first.as_deref()
    }

    /// The name last, if set.
    pub fn name_last(&self) -> Option<&str> {
        self.name_last.as_deref()
    }

    /// The email, if set.
    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    /// The phone, if set.
    pub fn phone(&self) -> Option<&str> {
        self.phone.as_deref()
    }

    /// The address, if set.
    pub fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }

    /// The city, if set.
    pub fn city(&self) -> Option<&str> {
        self.city.as_deref()
    }

    /// The country, if set.
    pub fn country(&self) -> Option<&str> {
        self.country.as_deref()
    }

    /// The JSON object PHP's `toArray` returns.
    pub fn to_value(&self) -> Value {
        Value::Object(object_without_nulls([
            ("clientFirstName", json!(self.name_first)),
            ("clientLastName", json!(self.name_last)),
            ("clientEmail", json!(self.email)),
            ("clientPhone", json!(self.phone)),
            ("clientAddress", json!(self.address)),
            ("clientCity", json!(self.city)),
            ("clientCountry", json!(self.country)),
        ]))
    }
}

fn validate_string_length(value: Option<&str>, field_name: &str, max_length: usize) -> Result<(), Error> {
    match value {
        Some(value) if value.len() > max_length => Err(invalid(format!(
            "{field_name} is too long (max {max_length} characters)"
        ))),
        _ => Ok(()),
    }
}
