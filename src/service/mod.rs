//! Port of `Services/WayForPayService.php`.

use std::sync::Arc;

use laravel::time::ExactDuration;
use serde_json::{Map, Value, json};

use crate::Error;
use crate::config::WayForPayConfig;
use crate::domain::Transaction;
use crate::http::{parse_response, post_json};
use crate::php;
use crate::signature::SignatureGenerator;

const BASE_URL: &str = "https://api.wayforpay.com/api";

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the service methods that read these fields are ported in later tasks"
    )
)]
pub(crate) const HOLD_TIMEOUT_NOT_ALLOWED_MESSAGE: &str = "holdTimeout is only supported for hold (AUTH) operations. \
     Use hold(), getHoldFormData() or holdCharge(). For token-based holds use holdChargeWithToken().";

#[expect(
    dead_code,
    reason = "the service methods that read these fields are ported in later tasks"
)]
pub struct WayForPayService {
    signature: Arc<SignatureGenerator>,
    merchant_account: String,
    merchant_domain: String,
    secret_key: String,
    timeout: ExactDuration,
    default_hold_timeout: Option<i64>,
}

impl WayForPayService {
    pub fn new(signature: Arc<SignatureGenerator>, config: &WayForPayConfig) -> Self {
        Self {
            signature,
            merchant_account: config.merchant_account.clone(),
            merchant_domain: config.merchant_domain.clone(),
            secret_key: config.secret_key.clone(),
            timeout: config.timeout,
            default_hold_timeout: config.default_hold_timeout,
        }
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the service methods that call the API are ported in later tasks"
        )
    )]
    pub(crate) async fn send_request(&self, data: Value) -> Result<Value, Error> {
        let response = post_json(BASE_URL, &data, self.timeout).await?;
        parse_response(&response, "API", None)
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the service methods that validate URLs are ported in later tasks"
        )
    )]
    pub(crate) fn validate_url(&self, url: &str, param: &str) -> Result<String, Error> {
        let scheme = php::parse_url_scheme(url).unwrap_or_default();
        if !php::filter_validate_url(url) || !matches!(scheme.as_str(), "http" | "https") {
            return Err(Error::InvalidArgument(format!(
                "Invalid {param}: must be a valid HTTP/HTTPS URL"
            )));
        }
        Ok(url.to_string())
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the service methods that build transaction payloads are ported in later tasks"
        )
    )]
    pub(crate) fn prepare_transaction_data(
        &self,
        transaction: &Transaction,
        is_hold: bool,
    ) -> Result<Map<String, Value>, Error> {
        let products = transaction.get_products()?;

        let mut data = Map::new();
        data.insert("merchantAccount".into(), json!(self.merchant_account));
        data.insert("merchantDomainName".into(), json!(self.merchant_domain));
        data.insert("orderReference".into(), json!(transaction.order_reference()));
        data.insert("orderDate".into(), json!(transaction.order_date()));
        data.insert("amount".into(), json!(transaction.amount()));
        data.insert("currency".into(), json!(transaction.currency()));
        data.insert(
            "productName".into(),
            json!(products.iter().map(|p| p.name()).collect::<Vec<_>>()),
        );
        data.insert(
            "productCount".into(),
            json!(products.iter().map(|p| p.count()).collect::<Vec<_>>()),
        );
        data.insert(
            "productPrice".into(),
            json!(products.iter().map(|p| p.price()).collect::<Vec<_>>()),
        );

        let hold_timeout = if is_hold {
            self.resolve_hold_timeout(transaction)?
        } else if transaction.hold_timeout().is_some() {
            return Err(Error::InvalidArgument(HOLD_TIMEOUT_NOT_ALLOWED_MESSAGE.to_string()));
        } else {
            None
        };

        let optional = [
            ("paymentSystems", transaction.payment_systems().map(Value::from)),
            (
                "defaultPaymentSystem",
                transaction.default_payment_system().map(Value::from),
            ),
            ("orderTimeout", transaction.order_timeout().map(Value::from)),
            ("orderLifetime", transaction.order_lifetime().map(Value::from)),
            ("regularMode", transaction.regular_mode().map(Value::from)),
            ("regularOn", transaction.regular_on().map(Value::from)),
            ("dateNext", transaction.date_next().map(Value::from)),
            ("dateEnd", transaction.date_end().map(Value::from)),
            ("regularCount", transaction.regular_count().map(Value::from)),
            ("regularAmount", transaction.regular_amount().map(Value::from)),
            ("holdTimeout", hold_timeout.map(Value::from)),
        ];
        data.extend(
            optional
                .into_iter()
                .filter_map(|(key, value)| Some((key.to_string(), value?))),
        );

        Ok(data)
    }

    fn resolve_hold_timeout(&self, transaction: &Transaction) -> Result<Option<i64>, Error> {
        let value = transaction.hold_timeout().or(self.default_hold_timeout);

        if value.is_some_and(|v| !(Transaction::HOLD_TIMEOUT_MIN..=Transaction::HOLD_TIMEOUT_MAX).contains(&v)) {
            return Err(Error::InvalidArgument(format!(
                "Hold timeout must be between {} and {} seconds. Check Transaction::$holdTimeout or the wayforpay.default_hold_timeout config value.",
                Transaction::HOLD_TIMEOUT_MIN,
                Transaction::HOLD_TIMEOUT_MAX
            )));
        }

        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use laravel::http::client;
    use serde_json::{Map, Value, json};

    use super::WayForPayService;
    use crate::Error;
    use crate::config::WayForPayConfig;
    use crate::php::json_encode;
    use crate::signature::SignatureGenerator;
    use crate::test_support::{app, fixture, transaction_from_fixture};

    fn service(default_hold_timeout: Option<i64>) -> WayForPayService {
        let config = WayForPayConfig {
            merchant_account: "test_merch_n1".into(),
            secret_key: "flk3409refn54t54t*FNJRET".into(),
            merchant_domain: "www.market.ua".into(),
            timeout: std::time::Duration::from_secs(30).into(),
            default_hold_timeout,
            debug: false,
        };
        WayForPayService::new(Arc::new(SignatureGenerator::new(&config.secret_key)), &config)
    }

    fn prepared(name: &str, is_hold: bool) -> (Result<Map<String, Value>, Error>, Value) {
        let fx = fixture(&format!("requests/{name}.json"));
        let service = service(fx["config"]["default_hold_timeout"].as_i64());
        let result = transaction_from_fixture(&fx["args"]["transaction"])
            .and_then(|transaction| service.prepare_transaction_data(&transaction, is_hold));
        (result, fx)
    }

    fn assert_prefix_of_sent_body(name: &str, is_hold: bool) {
        let (result, fx) = prepared(name, is_hold);
        let sent: Value = serde_json::from_str(fx["sent"][0]["body"].as_str().unwrap()).unwrap();
        let sent = sent.as_object().unwrap();
        let data = result.unwrap();

        assert!(data.len() >= 9, "{name}");
        assert!(data.len() <= sent.len(), "{name}");
        for ((key, value), (sent_key, sent_value)) in data.iter().zip(sent) {
            assert_eq!(key, sent_key, "{name}: key order");
            assert_eq!(json_encode(value), json_encode(sent_value), "{name}: {key}");
        }
        assert_eq!(
            data.contains_key("holdTimeout"),
            is_hold && sent.contains_key("holdTimeout"),
            "{name}"
        );
    }

    #[test]
    fn prepare_transaction_data_key_order() {
        assert_prefix_of_sent_body("charge_full", false);
    }

    #[test]
    fn prepare_transaction_data_matches_php_fixtures() {
        for name in ["charge_minimal", "charge_float_edge_amounts"] {
            assert_prefix_of_sent_body(name, false);
        }
        for name in [
            "hold_charge_full",
            "hold_charge_minimal",
            "hold_charge_default_hold_timeout",
            "hold_charge_transaction_hold_timeout_overrides_default",
        ] {
            assert_prefix_of_sent_body(name, true);
        }
    }

    #[test]
    fn prepare_transaction_data_errors_match_php_fixtures() {
        for (name, is_hold) in [
            ("charge_error_no_products", false),
            ("charge_error_hold_timeout_not_allowed", false),
            ("hold_charge_error_default_hold_timeout_above_max", true),
            ("hold_charge_error_default_hold_timeout_below_min", true),
        ] {
            let (result, fx) = prepared(name, is_hold);
            let err = result.unwrap_err();
            assert!(matches!(err, Error::InvalidArgument(_)), "{name}");
            assert_eq!(err.to_string(), fx["error"]["message"].as_str().unwrap(), "{name}");
        }
    }

    #[test]
    fn transaction_hold_timeout_beats_the_configured_default() {
        let (data, _) = prepared("hold_charge_transaction_hold_timeout_overrides_default", true);
        assert_eq!(data.unwrap()["holdTimeout"], 1_728_000);
    }

    #[test]
    fn hold_timeout_bounds_are_inclusive() {
        let fx = fixture("requests/hold_charge_minimal.json");
        let transaction = transaction_from_fixture(&fx["args"]["transaction"]).unwrap();
        for bound in [60, 1_728_000] {
            let data = service(Some(bound))
                .prepare_transaction_data(&transaction, true)
                .unwrap();
            assert_eq!(data["holdTimeout"], bound);
        }
    }

    #[test]
    fn hold_without_any_timeout_omits_the_key() {
        let fx = fixture("requests/hold_charge_minimal.json");
        let transaction = transaction_from_fixture(&fx["args"]["transaction"]).unwrap();
        let data = service(None).prepare_transaction_data(&transaction, true).unwrap();
        assert!(!data.contains_key("holdTimeout"));
    }

    #[test]
    fn validate_url_accepts_http_and_https() {
        let service = service(None);
        for url in ["http://example.com/a?b=1", "https://shop.example.com/wayforpay/webhook"] {
            assert_eq!(service.validate_url(url, "returnUrl").unwrap(), url);
        }
    }

    #[test]
    fn validate_url_rejects_other_schemes_and_garbage() {
        let service = service(None);
        for url in [
            "ftp://example.com/x",
            "javascript:alert(1)",
            "not a url",
            "",
            "HTTP://example.com",
            "https://",
        ] {
            let err = service.validate_url(url, "serviceUrl").unwrap_err();
            assert!(matches!(&err, Error::InvalidArgument(_)), "{url}");
            assert_eq!(
                err.to_string(),
                "Invalid serviceUrl: must be a valid HTTP/HTTPS URL",
                "{url}"
            );
        }
    }

    #[laravel::test(app = app)]
    async fn send_request_posts_json_to_the_api_and_parses_the_response() {
        let http = client::fake()
            .with(
                "api.wayforpay.com/*",
                client::response().body(r#"{"reasonCode":1100,"orderStatus":"Approved"}"#.to_string()),
            )
            .prevent_stray_requests();

        let result = service(None).send_request(json!({"a": 1, "b": [2]})).await.unwrap();

        assert_eq!(result, json!({"reasonCode": 1100, "orderStatus": "Approved"}));
        http.assert_sent_count(1).assert_sent(|request| {
            request.url() == "https://api.wayforpay.com/api"
                && request.body() == br#"{"a":1,"b":[2]}"#
                && request.has_header("content-type", "application/json")
        });
    }

    #[laravel::test(app = app)]
    async fn send_request_reports_failed_and_non_json_responses() {
        let http = client::fake().with(
            "api.wayforpay.com/*",
            client::response().status(500).body("down".to_string()),
        );
        let err = service(None).send_request(json!({})).await.unwrap_err();
        assert_eq!(err.to_string(), "API request failed");
        assert_eq!(err.response_data(), json!({"status": 500, "body": "down"}));
        drop(http);

        let _http = client::fake().with(
            "api.wayforpay.com/*",
            client::response().body("<html></html>".to_string()),
        );
        let err = service(None).send_request(json!({})).await.unwrap_err();
        assert!(matches!(err, Error::UnexpectedResponse(_)));
    }
}
