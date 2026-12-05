//! Recurring payment management through `regularApi`.

use serde_json::{Value, json};

use super::WayForPayService;
use crate::Error;
use crate::http::{parse_response, post_json};

const REGULAR_API_URL: &str = "https://api.wayforpay.com/regularApi";

impl WayForPayService {
    /// Suspends a recurring payment.
    pub async fn suspend_recurring(&self, order_reference: &str) -> Result<Value, Error> {
        self.send_regular_request("SUSPEND", order_reference).await
    }

    /// Resumes a recurring payment.
    pub async fn resume_recurring(&self, order_reference: &str) -> Result<Value, Error> {
        self.send_regular_request("RESUME", order_reference).await
    }

    /// Removes a recurring payment.
    pub async fn remove_recurring(&self, order_reference: &str) -> Result<Value, Error> {
        self.send_regular_request("REMOVE", order_reference).await
    }

    async fn send_regular_request(&self, request_type: &str, order_reference: &str) -> Result<Value, Error> {
        let data = json!({
            "requestType": request_type,
            "merchantAccount": self.merchant_account,
            "merchantPassword": self.secret_key,
            "orderReference": order_reference,
        });

        let response = post_json(REGULAR_API_URL, &data, self.timeout).await?;
        parse_response(&response, "API", None)
    }
}
