//! Ports of `Facades/WayForPay.php`, `Facades/Mms.php` and `Facades/WayForPayMms.php`.
//!
//! `laravel::resolve` is async, so every facade function is async, including the ones whose service method is sync.

use serde_json::{Map, Value};

use crate::Error;
use crate::domain::{AccountTransfer, Card, CardToken, CurrencyRates, Merchant, Partner, Product, Transaction};
use crate::mms::MmsService;
use crate::service::WayForPayService;

macro_rules! delegate {
    ($service:ty { $( $(#[$meta:meta])* $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty $(=> $aw:tt)?; )* }) => {
        $(
            $(#[$meta])*
            pub async fn $name($($arg: $ty),*) -> Result<$ret, Error> {
                laravel::resolve::<$service>()
                    .await
                    .map_err(Error::Container)?
                    .$name($($arg),*) $(.$aw)?
            }
        )*
    };
}

/// Static access to the [`WayForPayService`] singleton.
pub struct WayForPay;

impl WayForPay {
    delegate!(WayForPayService {
        purchase(tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> String;
        get_purchase_form_data(tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Value;
        hold(tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> String;
        get_hold_form_data(tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Value;
        create_invoice(tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Value => await;
        remove_invoice(order_reference: &str) -> Value => await;
        charge(tx: &Transaction, card: &Card, service_url: Option<&str>) -> Value => await;
        hold_charge(tx: &Transaction, card: &Card, service_url: Option<&str>) -> Value => await;
        charge_with_token(tx: &Transaction, token: &CardToken, service_url: Option<&str>) -> Value => await;
        hold_charge_with_token(tx: &Transaction, token: &CardToken, service_url: Option<&str>) -> Value => await;
        check_status(order_reference: &str) -> Value => await;
        get_currency_rates(order_date: i64, currency: Option<&str>) -> CurrencyRates => await;
        refund(order_reference: &str, amount: f64, currency: &str, comment: &str) -> Value => await;
        p2p_credit(
            order_reference: &str,
            amount: f64,
            currency: &str,
            card_beneficiary: &str,
            rec2_token: Option<&str>
        ) -> Value => await;
        settle(order_reference: &str, amount: f64, currency: &str, products: Option<&[Product]>) -> Value => await;
        get_verify_form_data(
            order_reference: &str,
            return_url: &str,
            service_url: Option<&str>,
            currency: Option<&str>
        ) -> Value;
        verify(order_reference: &str, return_url: &str, service_url: Option<&str>, currency: Option<&str>) -> String;
        #[deprecated(note = "never functioned: use verify() or get_verify_form_data()")]
        #[allow(deprecated)]
        verify_card(order_reference: &str, currency: Option<&str>) -> std::convert::Infallible;
        suspend_recurring(order_reference: &str) -> Value => await;
        resume_recurring(order_reference: &str) -> Value => await;
        remove_recurring(order_reference: &str) -> Value => await;
        p2p_account(transfer: &AccountTransfer) -> Value => await;
        handle_webhook(data: Value) -> Value => await;
        handle_webhook_request(request: &laravel::http::Request) -> Value => await;
    });

    /// `comment: None` sends PHP's default `"Hold cancelled"`.
    pub async fn cancel_hold(
        order_reference: &str,
        amount: f64,
        currency: &str,
        comment: Option<&str>,
    ) -> Result<Value, Error> {
        laravel::resolve::<WayForPayService>()
            .await
            .map_err(Error::Container)?
            .cancel_hold(order_reference, amount, currency, comment.unwrap_or("Hold cancelled"))
            .await
    }
}

/// Static access to the [`MmsService`] singleton.
pub struct Mms;

impl Mms {
    delegate!(MmsService {
        add_partner(partner: &Partner) -> Value => await;
        partner_info(partner_code: &str) -> Value => await;
        update_partner(partner_code: &str, updates: &Map<String, Value>) -> Value => await;
        add_merchant(merchant: &Merchant) -> Value => await;
        merchant_info(merchant_account_info: &str, secret_key: &str) -> Value => await;
        merchant_balance(to_date: Option<&str>) -> Value => await;
    });
}

pub type WayForPayMms = Mms;
