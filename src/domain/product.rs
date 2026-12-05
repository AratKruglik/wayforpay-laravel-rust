use serde_json::{Value, json};

use crate::Error;
use crate::domain::validate::{invalid, is_blank};

/// A product line of a transaction.
#[derive(Debug, Clone, PartialEq)]
pub struct Product {
    name: String,
    price: f64,
    count: i64,
}

impl Product {
    /// Builds the product, validating every field as PHP's constructor does.
    pub fn new(name: impl Into<String>, price: f64, count: i64) -> Result<Self, Error> {
        let name = name.into();
        if is_blank(&name) {
            return Err(invalid("Product name cannot be empty"));
        }
        if name.len() > 255 {
            return Err(invalid("Product name is too long (max 255 characters)"));
        }
        if price < 0.0 {
            return Err(invalid("Product price cannot be negative"));
        }
        if count < 1 {
            return Err(invalid("Product count must be at least 1"));
        }
        Ok(Self { name, price, count })
    }

    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The price.
    pub fn price(&self) -> f64 {
        self.price
    }

    /// The count.
    pub fn count(&self) -> i64 {
        self.count
    }

    /// The JSON object PHP's `toArray` returns.
    pub fn to_value(&self) -> Value {
        json!({"name": self.name, "price": self.price, "count": self.count})
    }
}
