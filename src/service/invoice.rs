//! Invoices: create and remove.

use serde_json::{Map, Value, json};

use super::{WayForPayService, is_php_truthy};
use crate::Error;
use crate::domain::Transaction;

const INVOICE_TIMEOUT: i64 = 86400;

impl WayForPayService {
    /// `return_url` is accepted and ignored, and `service_url` is sent unvalidated, as in PHP 3.2.0.
    pub async fn create_invoice(
        &self,
        transaction: &Transaction,
        _return_url: Option<&str>,
        service_url: Option<&str>,
    ) -> Result<Value, Error> {
        let mut data = self.prepare_transaction_data(transaction, false)?;
        data.insert("transactionType".into(), json!("CREATE_INVOICE"));
        data.insert("apiVersion".into(), json!(1));

        let signature = self.signature.generate_for_purchase(&data);

        data.insert("merchantAuthType".into(), json!("SimpleSignature"));
        data.insert("merchantSignature".into(), json!(signature));
        // `array_merge` overwrites a transaction `orderTimeout` in its original position, as `insert` does.
        data.insert("orderTimeout".into(), json!(INVOICE_TIMEOUT));

        if let Some(client) = transaction.client()
            && let Value::Object(fields) = client.to_value()
        {
            data.extend(fields);
        }
        if let Some(url) = service_url.filter(|url| is_php_truthy(url)) {
            data.insert("serviceUrl".into(), json!(url));
        }

        self.send_request(Value::Object(data)).await
    }

    /// Removes an invoice by its order reference.
    pub async fn remove_invoice(&self, order_reference: &str) -> Result<Value, Error> {
        let mut data = Map::new();
        data.insert("transactionType".into(), json!("REMOVE_INVOICE"));
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("orderReference".into(), json!(order_reference));
        data.insert("apiVersion".into(), json!(1));

        let signature = self.signature.generate_for_remove_invoice(&data);
        data.insert("merchantSignature".into(), json!(signature));

        self.send_request(Value::Object(data)).await
    }
}
