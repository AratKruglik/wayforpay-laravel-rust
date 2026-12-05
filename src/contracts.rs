//! Ports of `Contracts/WayForPayInterface.php` and `Contracts/MmsServiceInterface.php`.

use async_trait::async_trait;
use laravel::http::Request;
use serde_json::{Map, Value};

use crate::Error;
use crate::domain::{AccountTransfer, Card, CardToken, CurrencyRates, Merchant, Partner, Product, Transaction};

#[async_trait]
pub trait WayForPayInterface: Send + Sync {
    fn purchase(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error>;

    fn get_purchase_form_data(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    fn hold(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error>;

    fn get_hold_form_data(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    async fn create_invoice(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    async fn remove_invoice(&self, order_reference: &str) -> Result<Value, Error>;

    async fn charge(&self, tx: &Transaction, card: &Card, service_url: Option<&str>) -> Result<Value, Error>;

    async fn hold_charge(&self, tx: &Transaction, card: &Card, service_url: Option<&str>) -> Result<Value, Error>;

    async fn charge_with_token(
        &self,
        tx: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    async fn hold_charge_with_token(
        &self,
        tx: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    async fn check_status(&self, order_reference: &str) -> Result<Value, Error>;

    async fn get_currency_rates(&self, order_date: i64, currency: Option<&str>) -> Result<CurrencyRates, Error>;

    async fn refund(&self, order_reference: &str, amount: f64, currency: &str, comment: &str) -> Result<Value, Error>;

    /// PHP's default `comment` is `"Hold cancelled"`.
    async fn cancel_hold(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        comment: &str,
    ) -> Result<Value, Error>;

    async fn p2p_credit(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        card_beneficiary: &str,
        rec2_token: Option<&str>,
    ) -> Result<Value, Error>;

    async fn settle(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        products: Option<&[Product]>,
    ) -> Result<Value, Error>;

    /// `currency: None` means PHP's default `"UAH"`.
    fn get_verify_form_data(
        &self,
        order_reference: &str,
        return_url: &str,
        service_url: Option<&str>,
        currency: Option<&str>,
    ) -> Result<Value, Error>;

    /// `currency: None` means PHP's default `"UAH"`.
    fn verify(
        &self,
        order_reference: &str,
        return_url: &str,
        service_url: Option<&str>,
        currency: Option<&str>,
    ) -> Result<String, Error>;

    async fn suspend_recurring(&self, order_reference: &str) -> Result<Value, Error>;

    async fn resume_recurring(&self, order_reference: &str) -> Result<Value, Error>;

    async fn remove_recurring(&self, order_reference: &str) -> Result<Value, Error>;

    async fn p2p_account(&self, transfer: &AccountTransfer) -> Result<Value, Error>;

    async fn handle_webhook(&self, data: Value) -> Result<Value, Error>;

    async fn handle_webhook_request(&self, request: &Request) -> Result<Value, Error>;
}

#[async_trait]
pub trait MmsServiceInterface: Send + Sync {
    async fn add_partner(&self, partner: &Partner) -> Result<Value, Error>;

    async fn partner_info(&self, partner_code: &str) -> Result<Value, Error>;

    async fn update_partner(&self, partner_code: &str, updates: &Map<String, Value>) -> Result<Value, Error>;

    async fn add_merchant(&self, merchant: &Merchant) -> Result<Value, Error>;

    async fn merchant_info(&self, merchant_account_info: &str, secret_key: &str) -> Result<Value, Error>;

    async fn merchant_balance(&self, to_date: Option<&str>) -> Result<Value, Error>;
}
