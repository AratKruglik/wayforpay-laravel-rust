//! Webhook decoding and handling.

use std::time::{SystemTime, UNIX_EPOCH};

use laravel::http::{Request, header};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::WayForPayService;
use crate::Error;
use crate::events::WayForPayCallbackReceived;
use crate::php::{self, to_php_string};

const WEBHOOK_REQUIRED_FIELDS: [&str; 4] = [
    "merchantAccount",
    "orderReference",
    "transactionStatus",
    "merchantSignature",
];
const WEBHOOK_SIGNATURE_FIELDS: [&str; 8] = [
    "merchantAccount",
    "orderReference",
    "amount",
    "currency",
    "authCode",
    "cardPan",
    "transactionStatus",
    "reasonCode",
];

impl WayForPayService {
    /// Decodes the request like PHP and handles it. The request must have read its body.
    pub async fn handle_webhook_request(&self, request: &Request) -> Result<Value, Error> {
        let content_type = request.header(header::CONTENT_TYPE).unwrap_or_default();
        self.handle_webhook(decode_webhook_payload(request, content_type)).await
    }

    /// Verifies a decoded webhook payload, dispatches the event and builds the signed acknowledgment.
    pub async fn handle_webhook(&self, data: Value) -> Result<Value, Error> {
        let empty = Map::new();
        // PHP takes `array $data`; a JSON list has only integer keys, so it lacks every required field.
        let fields = data.as_object().unwrap_or(&empty);

        for field in WEBHOOK_REQUIRED_FIELDS {
            let present = match fields.get(field) {
                None | Some(Value::Null | Value::Array(_) | Value::Object(_)) => false,
                Some(Value::String(s)) => !s.is_empty(),
                Some(_) => true,
            };
            if !present {
                return Err(Error::WayForPay {
                    message: format!("Missing required webhook field: {field}"),
                    reason_code: None,
                    response_data: json!({}),
                    source: None,
                });
            }
        }

        let params: Vec<Value> = WEBHOOK_SIGNATURE_FIELDS
            .iter()
            .map(|field| fields.get(*field).cloned().unwrap_or_default())
            .collect();
        // PHP's `implode` warns on an array, and Laravel turns the warning into an exception before any check.
        if params.iter().any(|value| value.is_array() || value.is_object()) {
            return Err(Error::PhpWarning("Array to string conversion".into()));
        }
        if !self
            .signature
            .verify(&params, &to_php_string(&fields["merchantSignature"]))
        {
            return Err(Error::SignatureMismatch("Invalid webhook signature".into()));
        }

        let order_reference = to_php_string(&fields["orderReference"]);
        WayForPayCallbackReceived { data }
            .dispatch()
            .await
            .map_err(listener_error)?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX));
        Ok(self.build_webhook_response(&order_reference, now))
    }

    pub(crate) fn build_webhook_response(&self, order_reference: &str, time: i64) -> Value {
        let status = "accept";
        json!({
            "orderReference": order_reference,
            "status": status,
            "time": time,
            "signature": self.signature.generate_response_signature(order_reference, status, time),
        })
    }
}

// PHP lets a listener's exception propagate, so a WayForPay error from a listener reaches the handler as itself.
fn listener_error(error: laravel::Error) -> Error {
    match error.downcast_ref::<Error>() {
        Some(Error::WayForPay {
            message,
            reason_code,
            response_data,
            source,
        }) => Error::WayForPay {
            message: message.clone(),
            reason_code: *reason_code,
            response_data: response_data.clone(),
            source: source
                .is_some()
                .then(|| Box::new(ListenerCause(error.clone())) as Box<dyn std::error::Error + Send + Sync>),
        },
        Some(Error::SignatureMismatch(message)) => Error::SignatureMismatch(message.clone()),
        _ => Error::Dispatch(error),
    }
}

// The cause of a listener's `Error::WayForPay`, which cannot be cloned: it reads the cause through the shared error.
struct ListenerCause(laravel::Error);

impl ListenerCause {
    fn cause(&self) -> &(dyn std::error::Error + Send + Sync + 'static) {
        match self.0.downcast_ref::<Error>() {
            Some(Error::WayForPay {
                source: Some(source), ..
            }) => &**source,
            _ => unreachable!("a ListenerCause is built only from a WayForPay error that has a source"),
        }
    }
}

impl std::fmt::Display for ListenerCause {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.cause(), formatter)
    }
}

impl std::fmt::Debug for ListenerCause {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.cause(), formatter)
    }
}

impl std::error::Error for ListenerCause {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause().source()
    }
}

pub(crate) fn decode_webhook_payload(request: &Request, content_type: &str) -> Value {
    let content: &[u8] = request.content().map_or(&[], |bytes| bytes);
    let max_input_vars = laravel::config().server.max_input_vars;

    let mut all = body_input(request, content_type, content, max_input_vars);
    // `php://input` is empty for a multipart body, so `getContent()` gives PHP nothing to decode.
    let content = if sapi_media_type(content_type) == "multipart/form-data" {
        &[]
    } else {
        content
    };
    if let Some(query) = request.uri().query() {
        for (key, value) in php::parse_str(query.as_bytes(), max_input_vars) {
            all.entry(key).or_insert(value);
        }
    }

    if all.get("merchantAccount").is_some_and(|value| !value.is_null()) {
        return Value::Object(all);
    }

    if let Some(decoded @ (Value::Object(_) | Value::Array(_))) = json_decode(content) {
        return decoded;
    }

    if let Some(key) = all.keys().next().filter(|key| !php::is_php_integer_key(key))
        && let Some(decoded @ (Value::Object(_) | Value::Array(_))) = json_decode(key.as_bytes())
    {
        return decoded;
    }

    Value::Object(all)
}

// The body part of `$request->all()`: the JSON bag for JSON, otherwise `$_POST` as the PHP SAPI fills it.
fn body_input(request: &Request, content_type: &str, content: &[u8], max_input_vars: usize) -> Map<String, Value> {
    if content_type.contains("/json") || content_type.contains("+json") {
        // `(array) json_decode($content, true)`: a list keeps its integer keys, a scalar becomes key 0.
        return match json_decode(content) {
            Some(Value::Object(map)) => map,
            Some(Value::Array(items)) => items
                .into_iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), item))
                .collect(),
            None | Some(Value::Null) => Map::new(),
            Some(scalar) => Map::from_iter([("0".to_string(), scalar)]),
        };
    }

    match sapi_media_type(content_type).as_str() {
        "application/x-www-form-urlencoded" => php::parse_str(content, max_input_vars),
        "multipart/form-data" if request.content().is_some() => {
            php::parse_multipart_form_data(content, content_type, max_input_vars)
        }
        // A multipart body the framework parsed keeps no raw bytes, so its fields come from the framework input.
        "multipart/form-data" => request
            .parse::<Map<String, Value>>()
            .unwrap_or_default()
            .into_iter()
            .map(|(name, value)| (name.trim_start_matches(' ').replace([' ', '.'], "_"), value))
            .collect(),
        _ => Map::new(),
    }
}

// As the PHP SAPI matches it against its POST readers: lowercase, cut at `;`, `,` or space.
pub(crate) fn sapi_media_type(content_type: &str) -> String {
    content_type
        .split([';', ',', ' '])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

// PHP `json_decode`'s default depth of 512 allows at most 511 nested arrays and objects.
const JSON_MAX_NESTING: usize = 511;

// `None` where PHP's `json_decode($json, true)` returns `null` for invalid or too deeply nested input.
fn json_decode(json: &[u8]) -> Option<Value> {
    if json_nesting(json) > JSON_MAX_NESTING {
        return None;
    }
    // serde_json only recurses through a valid prefix, whose nesting the scan above has bounded.
    let mut deserializer = serde_json::Deserializer::from_slice(json);
    deserializer.disable_recursion_limit();
    let value = Value::deserialize(&mut deserializer).ok()?;
    deserializer.end().ok()?;
    Some(value)
}

fn json_nesting(json: &[u8]) -> usize {
    let (mut depth, mut deepest) = (0usize, 0usize);
    let (mut in_string, mut escaped) = (false, false);
    for &byte in json {
        if in_string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::WayForPayService;
    use crate::Error;
    use crate::config::WayForPayConfig;
    use crate::signature::SignatureGenerator;
    use crate::test_support::fixture;

    fn service() -> WayForPayService {
        let config = WayForPayConfig {
            merchant_account: "test_merch_n1".into(),
            secret_key: "flk3409refn54t54t*FNJRET".into(),
            merchant_domain: "www.market.ua".into(),
            timeout: std::time::Duration::from_secs(30).into(),
            default_hold_timeout: None,
            debug: false,
        };
        WayForPayService::new(Arc::new(SignatureGenerator::new(&config.secret_key)), &config)
    }

    #[test]
    fn response_signature_matches_php() {
        let signatures = fixture("signatures.json");
        let row = signatures
            .as_array()
            .unwrap()
            .iter()
            .find(|row| {
                row["method"] == "generateResponseSignature"
                    && row["data"] == json!({"orderReference": "ORD123", "status": "accept", "time": 1_700_000_000})
            })
            .unwrap();

        let response = service().build_webhook_response("ORD123", 1_700_000_000);

        assert_eq!(
            serde_json::to_string(&response).unwrap(),
            format!(
                r#"{{"orderReference":"ORD123","status":"accept","time":1700000000,"signature":{}}}"#,
                row["expected"]
            )
        );
    }

    #[test]
    fn listener_error_keeps_the_cause_chain() {
        let cause = Error::InvalidArgument("deepest".into());
        let listener = Error::WayForPay {
            message: "listener failed".into(),
            reason_code: None,
            response_data: json!({"a": 1}),
            source: Some(Box::new(Error::WayForPay {
                message: "inner".into(),
                reason_code: None,
                response_data: json!({}),
                source: Some(Box::new(cause)),
            })),
        };

        let error = super::listener_error(laravel::Error::from(listener));

        assert_eq!(error.to_string(), "listener failed");
        let first = std::error::Error::source(&error).unwrap();
        assert_eq!(first.to_string(), "inner");
        assert_eq!(first.source().unwrap().to_string(), "deepest");
    }

    #[test]
    fn json_nesting_ignores_brackets_in_strings() {
        assert_eq!(super::json_nesting(br#"{"a":["[{\"]",{"b":"}}"}]}"#), 3);
        assert_eq!(super::json_nesting(b"1"), 0);
        assert_eq!(super::json_nesting(b"]][["), 2);
    }

    #[test]
    fn sapi_media_type_matches_php_post_reader_lookup() {
        assert_eq!(
            super::sapi_media_type("Application/X-WWW-Form-Urlencoded; charset=UTF-8"),
            "application/x-www-form-urlencoded"
        );
        assert_eq!(super::sapi_media_type("multipart/form-data, x"), "multipart/form-data");
        assert_eq!(super::sapi_media_type(""), "");
    }
}
