use crate::Error;
use crate::domain::validate::{self, invalid};
use crate::domain::{Client, Product};

/// Constructor arguments of [`Transaction`].
#[derive(Debug, Clone, Default)]
pub struct TransactionInit {
    /// The order reference.
    pub order_reference: String,
    /// The amount.
    pub amount: f64,
    /// The currency.
    pub currency: String,
    /// The order date.
    pub order_date: i64,
    /// The client, if set.
    pub client: Option<Client>,
    /// The payment systems, if set.
    pub payment_systems: Option<String>,
    /// The default payment system, if set.
    pub default_payment_system: Option<String>,
    /// The order timeout, if set.
    pub order_timeout: Option<i64>,
    /// The order lifetime, if set.
    pub order_lifetime: Option<i64>,
    /// The regular mode, if set.
    pub regular_mode: Option<String>,
    /// The `regularOn` value, if set.
    pub regular_on: Option<String>,
    /// The date next, if set.
    pub date_next: Option<String>,
    /// The date end, if set.
    pub date_end: Option<String>,
    /// The regular count, if set.
    pub regular_count: Option<i64>,
    /// The regular amount, if set.
    pub regular_amount: Option<f64>,
    /// The hold timeout, if set.
    pub hold_timeout: Option<i64>,
}

/// A payment transaction.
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
    /// The smallest hold timeout, in seconds.
    pub const HOLD_TIMEOUT_MIN: i64 = 60;
    /// The largest hold timeout, in seconds.
    pub const HOLD_TIMEOUT_MAX: i64 = 1_728_000;

    /// Builds the transaction, validating every field as PHP's constructor does.
    pub fn new(init: TransactionInit) -> Result<Self, Error> {
        validate::validate_order_reference(&init.order_reference)?;
        validate_positive(Some(init.amount), "Amount", None)?;
        validate::validate_currency(&init.currency)?;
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

    /// Appends a product.
    pub fn add_product(&mut self, product: Product) -> &mut Self {
        self.products.push(product);
        self
    }

    /// Replaces the products.
    pub fn set_products(&mut self, products: Vec<Product>) -> &mut Self {
        self.products = products;
        self
    }

    /// The products, failing when there are none.
    pub fn products(&self) -> Result<&[Product], Error> {
        if self.products.is_empty() {
            return Err(invalid("Transaction must have at least one product"));
        }
        Ok(&self.products)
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

    /// The order date.
    pub fn order_date(&self) -> i64 {
        self.order_date
    }

    /// The client, if set.
    pub fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// The payment systems, if set.
    pub fn payment_systems(&self) -> Option<&str> {
        self.payment_systems.as_deref()
    }

    /// The default payment system, if set.
    pub fn default_payment_system(&self) -> Option<&str> {
        self.default_payment_system.as_deref()
    }

    /// The order timeout, if set.
    pub fn order_timeout(&self) -> Option<i64> {
        self.order_timeout
    }

    /// The order lifetime, if set.
    pub fn order_lifetime(&self) -> Option<i64> {
        self.order_lifetime
    }

    /// The regular mode, if set.
    pub fn regular_mode(&self) -> Option<&str> {
        self.regular_mode.as_deref()
    }

    /// The `regularOn` value, if set.
    pub fn regular_on(&self) -> Option<&str> {
        self.regular_on.as_deref()
    }

    /// The date next, if set.
    pub fn date_next(&self) -> Option<&str> {
        self.date_next.as_deref()
    }

    /// The date end, if set.
    pub fn date_end(&self) -> Option<&str> {
        self.date_end.as_deref()
    }

    /// The regular count, if set.
    pub fn regular_count(&self) -> Option<i64> {
        self.regular_count
    }

    /// The regular amount, if set.
    pub fn regular_amount(&self) -> Option<f64> {
        self.regular_amount
    }

    /// The hold timeout, if set.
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
