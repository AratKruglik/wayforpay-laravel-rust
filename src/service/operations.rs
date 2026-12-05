//! Status checks, refunds, hold settlement, P2P credit and P2P account transfers.

use serde_json::{Map, Value, json};

use super::WayForPayService;
use crate::Error;
use crate::domain::{AccountTransfer, Product};

impl WayForPayService {
    /// Fetches the status of a transaction.
    pub async fn check_status(&self, order_reference: &str) -> Result<Value, Error> {
        let mut data = Map::new();
        data.insert("transactionType".into(), json!("CHECK_STATUS"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("orderReference".into(), json!(order_reference));
        data.insert("apiVersion".into(), json!(1));

        let signature = self.signature.generate_for_check_status(&data);
        data.insert("merchantSignature".into(), json!(signature));

        self.send_request(Value::Object(data)).await
    }

    /// Refunds a transaction.
    pub async fn refund(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        comment: &str,
    ) -> Result<Value, Error> {
        let mut data = Map::new();
        data.insert("transactionType".into(), json!("REFUND"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("orderReference".into(), json!(order_reference));
        data.insert("amount".into(), json!(amount));
        data.insert("currency".into(), json!(currency));
        data.insert("comment".into(), json!(comment));
        data.insert("apiVersion".into(), json!(1));

        let signature = self.signature.generate_for_refund(&data);
        data.insert("merchantSignature".into(), json!(signature));

        self.send_request(Value::Object(data)).await
    }

    /// The facade fills PHP's default comment `"Hold cancelled"`.
    pub async fn cancel_hold(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        comment: &str,
    ) -> Result<Value, Error> {
        self.refund(order_reference, amount, currency, comment).await
    }

    /// Credits a card (P2P payout).
    pub async fn p2p_credit(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        card_beneficiary: &str,
        rec2_token: Option<&str>,
    ) -> Result<Value, Error> {
        let mut data = Map::new();
        data.insert("transactionType".into(), json!("P2P_CREDIT"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("orderReference".into(), json!(order_reference));
        data.insert("amount".into(), json!(amount));
        data.insert("currency".into(), json!(currency));
        data.insert("cardBeneficiary".into(), json!(card_beneficiary));
        data.insert("rec2Token".into(), json!(rec2_token));
        data.insert("apiVersion".into(), json!(1));

        let signature = self.signature.generate_for_p2p_credit(&data);
        data.insert("merchantSignature".into(), json!(signature));

        self.send_request(Value::Object(data)).await
    }

    /// Settles a held transaction.
    pub async fn settle(
        &self,
        order_reference: &str,
        amount: f64,
        currency: &str,
        products: Option<&[Product]>,
    ) -> Result<Value, Error> {
        let mut data = Map::new();
        data.insert("transactionType".into(), json!("SETTLE"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("orderReference".into(), json!(order_reference));
        data.insert("amount".into(), json!(amount));
        data.insert("currency".into(), json!(currency));
        data.insert("apiVersion".into(), json!(1));

        let signature = self.signature.generate_for_settle(&data);
        data.insert("merchantSignature".into(), json!(signature));

        if let Some(products) = products.filter(|products| !products.is_empty()) {
            data.insert(
                "productName".into(),
                json!(products.iter().map(Product::name).collect::<Vec<_>>()),
            );
            data.insert(
                "productPrice".into(),
                json!(products.iter().map(Product::price).collect::<Vec<_>>()),
            );
            data.insert(
                "productCount".into(),
                json!(products.iter().map(Product::count).collect::<Vec<_>>()),
            );
        }

        self.send_request(Value::Object(data)).await
    }

    /// Transfers money to a bank account.
    pub async fn p2p_account(&self, transfer: &AccountTransfer) -> Result<Value, Error> {
        let mut data = Map::new();
        data.insert("transactionType".into(), json!("P2P_ACCOUNT"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("apiVersion".into(), json!(1));
        if let Value::Object(fields) = transfer.to_value() {
            data.extend(fields);
        }

        let mut signed = Map::new();
        signed.insert("merchantAccount".into(), json!(self.merchant_account));
        signed.insert("orderReference".into(), json!(transfer.order_reference()));
        signed.insert("amount".into(), json!(transfer.amount()));
        signed.insert("currency".into(), json!(transfer.currency()));
        signed.insert("iban".into(), json!(transfer.iban()));
        signed.insert("okpo".into(), json!(transfer.okpo()));
        signed.insert("accountName".into(), json!(transfer.account_name()));
        let signature = self.signature.generate_for_p2p_account(&signed);
        data.insert("merchantSignature".into(), json!(signature));

        self.send_request(Value::Object(data)).await
    }
}
