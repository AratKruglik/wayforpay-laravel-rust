//! DTOs ported from the PHP package's `Domain` namespace. Every constructor runs the PHP `validate()` in the same order.

mod account_transfer;
mod card;
mod card_token;
mod client;
mod compensation_account;
mod compensation_card;
mod currency_rates;
mod merchant;
mod partner;
mod product;
mod transaction;
pub mod validate;

use serde_json::{Map, Value};

pub use account_transfer::{AccountTransfer, AccountTransferInit};
pub use card::Card;
pub use card_token::CardToken;
pub use client::{Client, ClientInit};
pub use compensation_account::CompensationAccount;
pub use compensation_card::{CompensationCard, CompensationCardInit};
pub use currency_rates::CurrencyRates;
pub use merchant::{Merchant, MerchantInit};
pub use partner::{Partner, PartnerInit};
pub use product::Product;
pub use transaction::{Transaction, TransactionInit};

/// PHP `array_filter([...], fn ($v) => $v !== null)`.
fn object_without_nulls<const N: usize>(entries: [(&'static str, Value); N]) -> Map<String, Value> {
    entries
        .into_iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| (key.to_string(), value))
        .collect()
}

/// PHP `$data += $other`: keys already present win.
fn union(into: &mut Map<String, Value>, other: Value) {
    if let Value::Object(map) = other {
        for (key, value) in map {
            into.entry(key).or_insert(value);
        }
    }
}
