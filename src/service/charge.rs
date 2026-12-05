//! Server-to-server charges with a card or a saved card token.

use serde_json::{Value, json};

use super::{WayForPayService, is_php_truthy};
use crate::Error;
use crate::domain::{Card, CardToken, Transaction};
use crate::http::middleware::current_client_ip;

const TRANSACTION_TYPE_SALE: &str = "SALE";
const TRANSACTION_TYPE_AUTH: &str = "AUTH";
const FALLBACK_CLIENT_IP: &str = "127.0.0.1";

enum Payable<'a> {
    Card(&'a Card),
    Token(&'a CardToken),
}

impl WayForPayService {
    /// Charges a card directly (host-to-host).
    pub async fn charge(
        &self,
        transaction: &Transaction,
        card: &Card,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        self.send_charge(transaction, Payable::Card(card), false, service_url)
            .await
    }

    /// Holds the amount on a card directly (host-to-host).
    pub async fn hold_charge(
        &self,
        transaction: &Transaction,
        card: &Card,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        self.send_charge(transaction, Payable::Card(card), true, service_url)
            .await
    }

    /// Charges a stored card token.
    pub async fn charge_with_token(
        &self,
        transaction: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        self.send_charge(transaction, Payable::Token(token), false, service_url)
            .await
    }

    /// Holds the amount on a stored card token.
    pub async fn hold_charge_with_token(
        &self,
        transaction: &Transaction,
        token: &CardToken,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        self.send_charge(transaction, Payable::Token(token), true, service_url)
            .await
    }

    async fn send_charge(
        &self,
        transaction: &Transaction,
        payable: Payable<'_>,
        is_hold: bool,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        let mut data = self.prepare_transaction_data(transaction, is_hold)?;
        data.insert("transactionType".into(), json!("CHARGE"));
        data.insert(
            "merchantTransactionType".into(),
            json!(if is_hold {
                TRANSACTION_TYPE_AUTH
            } else {
                TRANSACTION_TYPE_SALE
            }),
        );
        data.insert("merchantTransactionSecureType".into(), json!("AUTO"));
        data.insert("apiVersion".into(), json!(1));

        let payable_fields = match payable {
            Payable::Card(card) => card.to_value(),
            Payable::Token(token) => token.to_value(),
        };
        if let Value::Object(fields) = payable_fields {
            data.extend(fields);
        }
        let signature = self.signature.generate_for_charge(&data);
        data.insert("merchantSignature".into(), json!(signature));

        if let Some(client) = transaction.client() {
            if let Value::Object(fields) = client.to_value() {
                data.extend(fields);
            }
            data.entry("clientIpAddress")
                .or_insert_with(|| json!(current_client_ip().unwrap_or_else(|| FALLBACK_CLIENT_IP.into())));
        }
        if let Some(url) = service_url.filter(|url| is_php_truthy(url)) {
            data.insert("serviceUrl".into(), json!(url));
        }

        self.send_request(Value::Object(data)).await
    }
}
