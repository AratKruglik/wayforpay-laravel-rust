use crate::Error;
use crate::domain::validate::{self, invalid};
use crate::domain::{Client, Product};

/// Constructor arguments of [`Transaction`].
#[derive(Debug, Clone, Default)]
pub struct TransactionInit {
    pub order_reference: String,
    pub amount: f64,
    pub currency: String,
    pub order_date: i64,
    pub client: Option<Client>,
    pub payment_systems: Option<String>,
    pub default_payment_system: Option<String>,
    pub order_timeout: Option<i64>,
    pub order_lifetime: Option<i64>,
    pub regular_mode: Option<String>,
    pub regular_on: Option<String>,
    pub date_next: Option<String>,
    pub date_end: Option<String>,
    pub regular_count: Option<i64>,
    pub regular_amount: Option<f64>,
    pub hold_timeout: Option<i64>,
}

/// PHP `Transaction`.
#[derive(Debug, Clone)]
pub struct Transaction {
    order_reference: String,
    amount: f64,
    currency: String,
    order_date: i64,
    client: Option<Client>,
    payment_systems: Option<String>,
    default_payment_system: Option<String>,
    order_timeout: Option<i64>,
    order_lifetime: Option<i64>,
    regular_mode: Option<String>,
    regular_on: Option<String>,
    date_next: Option<String>,
    date_end: Option<String>,
    regular_count: Option<i64>,
    regular_amount: Option<f64>,
    hold_timeout: Option<i64>,
    products: Vec<Product>,
}

impl Transaction {
    pub const HOLD_TIMEOUT_MIN: i64 = 60;
    pub const HOLD_TIMEOUT_MAX: i64 = 1_728_000;

    pub fn new(init: TransactionInit) -> Result<Self, Error> {
        validate::assert_valid_order_reference(&init.order_reference)?;
        validate_positive(Some(init.amount), "Amount", None)?;
        validate::assert_valid_currency(&init.currency)?;
        validate_positive(
            Some(init.order_date),
            "Order date",
            Some("Order date must be a valid Unix timestamp"),
        )?;
        validate_positive(init.order_timeout, "Order timeout", None)?;
        validate_positive(init.order_lifetime, "Order lifetime", None)?;
        validate_positive(init.regular_amount, "Regular amount", None)?;
        if init.regular_count.is_some_and(|count| count < 1) {
            return Err(invalid("Regular count must be at least 1"));
        }
        if init
            .hold_timeout
            .is_some_and(|hold| !(Self::HOLD_TIMEOUT_MIN..=Self::HOLD_TIMEOUT_MAX).contains(&hold))
        {
            return Err(invalid(format!(
                "Hold timeout must be between {} and {}",
                Self::HOLD_TIMEOUT_MIN,
                Self::HOLD_TIMEOUT_MAX
            )));
        }
        Ok(Self {
            order_reference: init.order_reference,
            amount: init.amount,
            currency: init.currency,
            order_date: init.order_date,
            client: init.client,
            payment_systems: init.payment_systems,
            default_payment_system: init.default_payment_system,
            order_timeout: init.order_timeout,
            order_lifetime: init.order_lifetime,
            regular_mode: init.regular_mode,
            regular_on: init.regular_on,
            date_next: init.date_next,
            date_end: init.date_end,
            regular_count: init.regular_count,
            regular_amount: init.regular_amount,
            hold_timeout: init.hold_timeout,
            products: Vec::new(),
        })
    }

    pub fn add_product(&mut self, product: Product) -> &mut Self {
        self.products.push(product);
        self
    }

    pub fn set_products(&mut self, products: Vec<Product>) -> &mut Self {
        self.products = products;
        self
    }

    pub fn get_products(&self) -> Result<&[Product], Error> {
        if self.products.is_empty() {
            return Err(invalid("Transaction must have at least one product"));
        }
        Ok(&self.products)
    }

    pub fn order_reference(&self) -> &str {
        &self.order_reference
    }

    pub fn amount(&self) -> f64 {
        self.amount
    }

    pub fn currency(&self) -> &str {
        &self.currency
    }

    pub fn order_date(&self) -> i64 {
        self.order_date
    }

    pub fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    pub fn payment_systems(&self) -> Option<&str> {
        self.payment_systems.as_deref()
    }

    pub fn default_payment_system(&self) -> Option<&str> {
        self.default_payment_system.as_deref()
    }

    pub fn order_timeout(&self) -> Option<i64> {
        self.order_timeout
    }

    pub fn order_lifetime(&self) -> Option<i64> {
        self.order_lifetime
    }

    pub fn regular_mode(&self) -> Option<&str> {
        self.regular_mode.as_deref()
    }

    pub fn regular_on(&self) -> Option<&str> {
        self.regular_on.as_deref()
    }

    pub fn date_next(&self) -> Option<&str> {
        self.date_next.as_deref()
    }

    pub fn date_end(&self) -> Option<&str> {
        self.date_end.as_deref()
    }

    pub fn regular_count(&self) -> Option<i64> {
        self.regular_count
    }

    pub fn regular_amount(&self) -> Option<f64> {
        self.regular_amount
    }

    pub fn hold_timeout(&self) -> Option<i64> {
        self.hold_timeout
    }
}

fn validate_positive<T: PartialOrd + Default>(
    value: Option<T>,
    field_name: &str,
    message: Option<&str>,
) -> Result<(), Error> {
    match value {
        Some(value) if value <= T::default() => Err(invalid(
            message.map_or_else(|| format!("{field_name} must be greater than 0"), str::to_string),
        )),
        _ => Ok(()),
    }
}
