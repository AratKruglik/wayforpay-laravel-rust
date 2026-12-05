//! The service traits behind the facades.

use async_trait::async_trait;
use laravel::http::Request;
use serde_json::{Map, Value};

use crate::Error;
use crate::domain::{AccountTransfer, Card, CardToken, CurrencyRates, Merchant, Partner, Product, Transaction};
use crate::service::WayForPayService;

/// The WayForPay operations, implemented by `WayForPayService`.
#[async_trait]
pub trait WayForPayApi: Send + Sync {
    /// Builds the HTML auto-submit form for the purchase widget.
    fn purchase(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error>;

    /// Builds the signed form fields for the purchase widget.
    fn purchase_form_data(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    /// Builds the HTML auto-submit form for a hold (AUTH) payment.
    fn hold(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error>;

    /// Builds the signed form fields for a hold payment.
    fn hold_form_data(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    /// Creates an invoice and returns the API response.
    async fn create_invoice(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    /// Removes an invoice by its order reference.
    async fn remove_invoice(&self, order_reference: &str) -> Result<Value, Error>;

    /// Charges a card directly (host-to-host).
    async fn charge(&self, tx: &Transaction, card: &Card, service_url: Option<&str>) -> Result<Value, Error>;

    /// Holds the amount on a card directly (host-to-host).
    async fn hold_charge(&self, tx: &Transaction, card: &Card, service_url: Option<&str>) -> Result<Value, Error>;

    /// Charges a stored card token.
    async fn charge_with_token(
        &self,
        tx: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    /// Holds the amount on a stored card token.
    async fn hold_charge_with_token(
        &self,
        tx: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error>;

    /// Fetches the status of a transaction.
    async fn check_status(&self, order_reference: &str) -> Result<Value, Error>;

    /// Fetches the currency rates for a date, optionally for one currency.
    async fn currency_rates(&self, order_date: i64, currency: Option<&str>) -> Result<CurrencyRates, Error>;

    /// Refunds a transaction.
    async fn refund(&self, order_reference: &str, amount: f64, currency: &str, comment: &str) -> Result<Value, Error>;

    /// PHP's default `comment` is `"Hold cancelled"`.
    async fn cancel_hold(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        comment: &str,
    ) -> Result<Value, Error>;

    /// Credits a card (P2P payout).
    async fn p2p_credit(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        card_beneficiary: &str,
        rec2_token: Option<&str>,
    ) -> Result<Value, Error>;

    /// Settles a held transaction.
    async fn settle(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        products: Option<&[Product]>,
    ) -> Result<Value, Error>;

    /// `currency: None` means PHP's default `"UAH"`.
    fn verify_form_data(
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

    /// Suspends a recurring payment.
    async fn suspend_recurring(&self, order_reference: &str) -> Result<Value, Error>;

    /// Resumes a recurring payment.
    async fn resume_recurring(&self, order_reference: &str) -> Result<Value, Error>;

    /// Removes a recurring payment.
    async fn remove_recurring(&self, order_reference: &str) -> Result<Value, Error>;

    /// Transfers money to a bank account.
    async fn p2p_account(&self, transfer: &AccountTransfer) -> Result<Value, Error>;

    /// Verifies a decoded webhook payload, dispatches the event and builds the signed acknowledgment.
    async fn handle_webhook(&self, data: Value) -> Result<Value, Error>;

    /// Decodes the request body with PHP's rules, then handles it like `handle_webhook`.
    async fn handle_webhook_request(&self, request: &Request) -> Result<Value, Error>;
}

#[async_trait]
impl WayForPayApi for WayForPayService {
    fn purchase(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error> {
        Self::purchase(self, tx, return_url, service_url)
    }

    fn purchase_form_data(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        Self::purchase_form_data(self, tx, return_url, service_url)
    }

    fn hold(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error> {
        Self::hold(self, tx, return_url, service_url)
    }

    fn hold_form_data(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        Self::hold_form_data(self, tx, return_url, service_url)
    }

    async fn create_invoice(
        &self,
        tx: &Transaction,
        return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        Self::create_invoice(self, tx, return_url, service_url).await
    }

    async fn remove_invoice(&self, order_reference: &str) -> Result<Value, Error> {
        Self::remove_invoice(self, order_reference).await
    }

    async fn charge(&self, tx: &Transaction, card: &Card, service_url: Option<&str>) -> Result<Value, Error> {
        Self::charge(self, tx, card, service_url).await
    }

    async fn hold_charge(&self, tx: &Transaction, card: &Card, service_url: Option<&str>) -> Result<Value, Error> {
        Self::hold_charge(self, tx, card, service_url).await
    }

    async fn charge_with_token(
        &self,
        tx: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        Self::charge_with_token(self, tx, token, service_url).await
    }

    async fn hold_charge_with_token(
        &self,
        tx: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        Self::hold_charge_with_token(self, tx, token, service_url).await
    }

    async fn check_status(&self, order_reference: &str) -> Result<Value, Error> {
        Self::check_status(self, order_reference).await
    }

    async fn currency_rates(&self, order_date: i64, currency: Option<&str>) -> Result<CurrencyRates, Error> {
        Self::currency_rates(self, order_date, currency).await
    }

    async fn refund(&self, order_reference: &str, amount: f64, currency: &str, comment: &str) -> Result<Value, Error> {
        Self::refund(self, order_reference, amount, currency, comment).await
    }

    async fn cancel_hold(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        comment: &str,
    ) -> Result<Value, Error> {
        Self::cancel_hold(self, order_reference, amount, currency, comment).await
    }

    async fn p2p_credit(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        card_beneficiary: &str,
        rec2_token: Option<&str>,
    ) -> Result<Value, Error> {
        Self::p2p_credit(self, order_reference, amount, currency, card_beneficiary, rec2_token).await
    }

    async fn settle(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        products: Option<&[Product]>,
    ) -> Result<Value, Error> {
        Self::settle(self, order_reference, amount, currency, products).await
    }

    fn verify_form_data(
        &self,
        order_reference: &str,
        return_url: &str,
        service_url: Option<&str>,
        currency: Option<&str>,
    ) -> Result<Value, Error> {
        Self::verify_form_data(self, order_reference, return_url, service_url, currency)
    }

    fn verify(
        &self,
        order_reference: &str,
        return_url: &str,
        service_url: Option<&str>,
        currency: Option<&str>,
    ) -> Result<String, Error> {
        Self::verify(self, order_reference, return_url, service_url, currency)
    }

    async fn suspend_recurring(&self, order_reference: &str) -> Result<Value, Error> {
        Self::suspend_recurring(self, order_reference).await
    }

    async fn resume_recurring(&self, order_reference: &str) -> Result<Value, Error> {
        Self::resume_recurring(self, order_reference).await
    }

    async fn remove_recurring(&self, order_reference: &str) -> Result<Value, Error> {
        Self::remove_recurring(self, order_reference).await
    }

    async fn p2p_account(&self, transfer: &AccountTransfer) -> Result<Value, Error> {
        Self::p2p_account(self, transfer).await
    }

    async fn handle_webhook(&self, data: Value) -> Result<Value, Error> {
        Self::handle_webhook(self, data).await
    }

    async fn handle_webhook_request(&self, request: &Request) -> Result<Value, Error> {
        Self::handle_webhook_request(self, request).await
    }
}

/// The marketplace (MMS) operations, implemented by `MmsService`.
#[async_trait]
pub trait MmsApi: Send + Sync {
    /// Registers a partner.
    async fn add_partner(&self, partner: &Partner) -> Result<Value, Error>;

    /// Fetches a partner by its code.
    async fn partner_info(&self, partner_code: &str) -> Result<Value, Error>;

    /// Updates the given fields of a partner.
    async fn update_partner(&self, partner_code: &str, updates: &Map<String, Value>) -> Result<Value, Error>;

    /// Registers a merchant.
    async fn add_merchant(&self, merchant: &Merchant) -> Result<Value, Error>;

    /// Fetches the information of a merchant.
    async fn merchant_info(&self, merchant_account_info: &str, secret_key: &str) -> Result<Value, Error>;

    /// Fetches the merchant balance up to a date.
    async fn merchant_balance(&self, to_date: Option<&str>) -> Result<Value, Error>;
}
