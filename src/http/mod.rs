//! The webhook handler, the client-IP middleware, and the port of `Services/Concerns/HandlesApiResponse.php` and the
//! HTTP call of `sendRequest`.

pub mod handlers;
pub mod middleware;

use laravel::http::client::{self, Response};
use laravel::time::ExactDuration;
use serde_json::{Value, json};

use crate::Error;
use crate::enums::ReasonCode;
use crate::php;

/// Laravel `asJson()->timeout()->post()`: the body is `php::json_encode` verbatim.
pub(crate) async fn post_json(url: &str, body: &Value, timeout: ExactDuration) -> Result<Response, Error> {
    Ok(client::post(url)
        .body(php::json_encode(body), "application/json")
        .accept_json()
        .timeout(timeout)
        .await?)
}

/// PHP `HandlesApiResponse::parseResponse`.
///
/// The PHP return type is `array|string`, so a body that decodes to `null` or a JSON scalar other than a string
/// is a `TypeError` there and [`Error::UnexpectedResponse`] here.
pub(crate) fn parse_response(
    response: &Response,
    error_prefix: &str,
    return_key: Option<&str>,
) -> Result<Value, Error> {
    if response.failed() {
        return Err(Error::WayForPay {
            message: format!("{error_prefix} request failed"),
            reason_code: None,
            response_data: json!({"status": response.status().as_u16(), "body": response.text()}),
            source: None,
        });
    }

    let unexpected = || Error::UnexpectedResponse(format!("{error_prefix} response is not a JSON array or string"));
    let json = response.json::<Value>().unwrap_or(Value::Null);
    let reason_code = json
        .get("reasonCode")
        .filter(|code| !code.is_null())
        .and_then(|code| ReasonCode::try_from_i64(php::to_php_int(code)));

    if let Some(code) = reason_code
        && !code.is_success()
        && !code.is_pending()
    {
        let message = match json.get("reason") {
            None | Some(Value::Null) => code.description().to_string(),
            Some(Value::String(reason)) => reason.clone(),
            Some(_) => return Err(unexpected()),
        };
        return Err(Error::WayForPay {
            message,
            reason_code: Some(code),
            response_data: json,
            source: None,
        });
    }

    let result = match return_key {
        None => json,
        Some(key) => match json.get(key).filter(|value| !value.is_null()) {
            Some(value) => value.clone(),
            None if json.is_array() || json.is_object() => {
                return Err(Error::WayForPay {
                    message: format!("Failed to retrieve {key} from API response"),
                    reason_code,
                    response_data: json,
                    source: None,
                });
            }
            None => return Err(unexpected()),
        },
    };

    match result {
        Value::Array(_) | Value::Object(_) | Value::String(_) => Ok(result),
        _ => Err(unexpected()),
    }
}

#[cfg(test)]
mod tests {
    use laravel::http::client::{self, HttpFake, Response};
    use laravel::time::ExactDuration;
    use serde_json::{Value, json};

    use super::{parse_response, post_json};
    use crate::Error;
    use crate::enums::ReasonCode;
    use crate::test_support::{app, fixture};

    const URL: &str = "https://api.wayforpay.com/api";

    fn timeout() -> ExactDuration {
        std::time::Duration::from_secs(30).into()
    }

    fn fake(status: u16, body: &str) -> HttpFake {
        client::fake()
            .with(
                "api.wayforpay.com/*",
                client::response().status(status).body(body.to_string()),
            )
            .prevent_stray_requests()
    }

    async fn respond(status: u16, body: &str) -> (HttpFake, Response) {
        let http = fake(status, body);
        let response = post_json(URL, &json!({}), timeout()).await.unwrap();
        (http, response)
    }

    async fn parse(status: u16, body: &str, key: Option<&str>) -> Result<Value, Error> {
        let (_http, response) = respond(status, body).await;
        parse_response(&response, "API", key)
    }

    fn wayforpay(err: Error) -> (String, Option<ReasonCode>, Value) {
        match err {
            Error::WayForPay {
                message,
                reason_code,
                response_data,
                ..
            } => (message, reason_code, response_data),
            other => panic!("expected Error::WayForPay, got {other:?}"),
        }
    }

    #[laravel::test(app = app)]
    async fn failed_response_carries_status_and_body() {
        let (message, reason_code, data) = wayforpay(parse(500, "Internal Server Error", None).await.unwrap_err());
        assert_eq!(message, "API request failed");
        assert_eq!(reason_code, None);
        assert_eq!(data, json!({"status": 500, "body": "Internal Server Error"}));
    }

    #[laravel::test(app = app)]
    async fn error_prefix_is_used_in_failed_message() {
        let (_http, response) = respond(404, "").await;
        let (message, ..) = wayforpay(parse_response(&response, "Currency rates", None).unwrap_err());
        assert_eq!(message, "Currency rates request failed");
    }

    #[laravel::test(app = app)]
    async fn declined_reason_code_uses_reason_message() {
        let body = r#"{"reasonCode":1101,"reason":"Declined"}"#;
        let (message, reason_code, data) = wayforpay(parse(200, body, None).await.unwrap_err());
        assert_eq!(message, "Declined");
        assert_eq!(reason_code, Some(ReasonCode::DeclinedByIssuer));
        assert_eq!(data, json!({"reasonCode": 1101, "reason": "Declined"}));
    }

    #[laravel::test(app = app)]
    async fn declined_reason_code_without_reason_uses_description() {
        let (message, reason_code, _) = wayforpay(parse(200, r#"{"reasonCode":1101}"#, None).await.unwrap_err());
        assert_eq!(message, ReasonCode::DeclinedByIssuer.description());
        assert_eq!(reason_code, Some(ReasonCode::DeclinedByIssuer));
    }

    #[laravel::test(app = app)]
    async fn declined_reason_code_with_null_reason_uses_description() {
        let body = r#"{"reasonCode":1101,"reason":null}"#;
        let (message, ..) = wayforpay(parse(200, body, None).await.unwrap_err());
        assert_eq!(message, ReasonCode::DeclinedByIssuer.description());
    }

    #[laravel::test(app = app)]
    async fn non_string_reason_is_a_type_error_like_php() {
        let err = parse(200, r#"{"reasonCode":1101,"reason":5}"#, None).await.unwrap_err();
        assert!(matches!(err, Error::UnexpectedResponse(_)));
    }

    #[laravel::test(app = app)]
    async fn string_reason_code_is_cast_like_php() {
        let body = r#"{"reasonCode":"1101","reason":"Declined"}"#;
        let (_, reason_code, _) = wayforpay(parse(200, body, None).await.unwrap_err());
        assert_eq!(reason_code, Some(ReasonCode::DeclinedByIssuer));
        assert!(parse(200, r#"{"reasonCode":"1100"}"#, None).await.is_ok());
        let (_, reason_code, _) = wayforpay(parse(200, r#"{"reasonCode":" 1101abc"}"#, None).await.unwrap_err());
        assert_eq!(reason_code, Some(ReasonCode::DeclinedByIssuer));
        assert!(parse(200, r#"{"reasonCode":"abc"}"#, None).await.is_ok());
    }

    #[laravel::test(app = app)]
    async fn float_and_bool_reason_codes_are_cast_like_php() {
        let (_, reason_code, _) = wayforpay(parse(200, r#"{"reasonCode":1101.9}"#, None).await.unwrap_err());
        assert_eq!(reason_code, Some(ReasonCode::DeclinedByIssuer));
        assert!(parse(200, r#"{"reasonCode":false}"#, None).await.is_ok());
        assert!(parse(200, r#"{"reasonCode":null}"#, None).await.is_ok());
    }

    #[laravel::test(app = app)]
    async fn pending_reason_code_is_not_an_error() {
        let result = parse(200, r#"{"reasonCode":5105}"#, None).await.unwrap();
        assert_eq!(result, json!({"reasonCode": 5105}));
    }

    #[laravel::test(app = app)]
    async fn unknown_reason_code_is_not_an_error() {
        let result = parse(200, r#"{"reasonCode":9999}"#, None).await.unwrap();
        assert_eq!(result, json!({"reasonCode": 9999}));
    }

    #[laravel::test(app = app)]
    async fn success_reason_code_is_not_an_error() {
        assert!(parse(200, r#"{"reasonCode":1100}"#, None).await.is_ok());
        assert!(parse(200, r#"{"reasonCode":4100}"#, None).await.is_ok());
    }

    #[laravel::test(app = app)]
    async fn return_key_returns_the_value() {
        let result = parse(200, r#"{"reasonCode":1100,"url":"https://x"}"#, Some("url"))
            .await
            .unwrap();
        assert_eq!(result, json!("https://x"));
    }

    #[laravel::test(app = app)]
    async fn missing_return_key_fails() {
        let (message, reason_code, data) =
            wayforpay(parse(200, r#"{"reasonCode":1100}"#, Some("url")).await.unwrap_err());
        assert_eq!(message, "Failed to retrieve url from API response");
        assert_eq!(reason_code, Some(ReasonCode::Ok));
        assert_eq!(data, json!({"reasonCode": 1100}));
    }

    #[laravel::test(app = app)]
    async fn missing_return_key_carries_both_reason_and_reason_code() {
        let body = r#"{"reasonCode":1100,"reason":"Ok","someOtherField":"value"}"#;
        let (_, reason_code, data) = wayforpay(parse(200, body, Some("expectedKeyThatIsMissing")).await.unwrap_err());
        assert_eq!(reason_code, Some(ReasonCode::Ok));
        assert_eq!(data["reason"], "Ok");
        assert_eq!(data["someOtherField"], "value");
    }

    #[laravel::test(app = app)]
    async fn null_return_key_counts_as_missing() {
        let body = r#"{"url":null}"#;
        let (message, reason_code, _) = wayforpay(parse(200, body, Some("url")).await.unwrap_err());
        assert_eq!(message, "Failed to retrieve url from API response");
        assert_eq!(reason_code, None);
    }

    #[laravel::test(app = app)]
    async fn return_key_on_a_json_list_fails_with_the_list_as_data() {
        let (message, _, data) = wayforpay(parse(200, "[1,2]", Some("url")).await.unwrap_err());
        assert_eq!(message, "Failed to retrieve url from API response");
        assert_eq!(data, json!([1, 2]));
    }

    #[laravel::test(app = app)]
    async fn return_key_with_a_non_array_value_is_a_type_error_like_php() {
        let err = parse(200, r#"{"rate":1.5}"#, Some("rate")).await.unwrap_err();
        assert!(matches!(err, Error::UnexpectedResponse(_)));
    }

    #[laravel::test(app = app)]
    async fn non_json_body_is_an_unexpected_response() {
        let err = parse(200, "<html>Service temporarily unavailable</html>", None)
            .await
            .unwrap_err();
        assert!(matches!(&err, Error::UnexpectedResponse(m) if m == "API response is not a JSON array or string"));
        assert_eq!(err.to_string(), "API response is not a JSON array or string");
        assert!(!err.is_wayforpay_error());
        assert_eq!(err.reason_code(), None);
        assert_eq!(err.response_data(), json!({}));
    }

    #[laravel::test(app = app)]
    async fn unexpected_response_message_uses_the_error_prefix() {
        let (_http, response) = respond(200, "oops").await;
        let err = parse_response(&response, "Currency rates", None).unwrap_err();
        assert_eq!(err.to_string(), "Currency rates response is not a JSON array or string");
    }

    #[laravel::test(app = app)]
    async fn scalar_json_bodies_are_unexpected_responses() {
        for body in ["", "null", "true", "false", "42", "1.5"] {
            let err = parse(200, body, None).await.unwrap_err();
            assert!(matches!(err, Error::UnexpectedResponse(_)), "body {body:?}");
        }
    }

    #[laravel::test(app = app)]
    async fn json_string_body_is_returned_as_a_string() {
        assert_eq!(parse(200, r#""hello""#, None).await.unwrap(), json!("hello"));
    }

    #[laravel::test(app = app)]
    async fn json_string_body_with_a_return_key_is_a_type_error_like_php() {
        let err = parse(200, r#""hello""#, Some("url")).await.unwrap_err();
        assert!(matches!(err, Error::UnexpectedResponse(_)));
    }

    #[laravel::test(app = app)]
    async fn empty_json_object_is_returned() {
        assert_eq!(parse(200, "{}", None).await.unwrap(), json!({}));
    }

    #[laravel::test(app = app)]
    async fn post_json_sends_php_json_encode_as_raw_body() {
        let http = fake(200, "{}");
        let body = json!({"productName": ["Футболка", "a/b"], "amount": 100.0, "empty": {}});
        post_json(URL, &body, timeout()).await.unwrap();

        let sent = http.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].url(), URL);
        assert_eq!(sent[0].method(), &laravel::http::Method::POST);
        assert_eq!(
            std::str::from_utf8(sent[0].body()).unwrap(),
            r#"{"productName":["\u0424\u0443\u0442\u0431\u043e\u043b\u043a\u0430","a\/b"],"amount":100,"empty":[]}"#
        );
        assert!(sent[0].has_header("content-type", "application/json"));
        assert!(sent[0].has_header("accept", "application/json"));
    }

    #[laravel::test(app = app)]
    async fn post_json_sends_empty_object_as_empty_array() {
        let http = fake(200, "{}");
        post_json(URL, &json!({}), timeout()).await.unwrap();
        assert_eq!(http.sent()[0].body(), b"[]");
    }

    #[laravel::test(app = app)]
    async fn connection_failure_is_an_http_error() {
        let _http = client::fake()
            .with("api.wayforpay.com/*", client::failed_connection())
            .prevent_stray_requests();
        let err = post_json(URL, &json!({}), timeout()).await.unwrap_err();
        assert!(matches!(err, Error::Http(_)));
    }

    #[laravel::test(app = app)]
    async fn parse_response_matches_php_fixtures() {
        let names = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/requests"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with("check_status_") || name.starts_with("parse_response_"))
            .collect::<Vec<_>>();
        assert!(names.len() >= 14);

        for name in names {
            let fx = fixture(&format!("requests/{name}"));
            let status = fx["fake_response"]["status"].as_u64().unwrap() as u16;
            let (prefix, key) = match fx["call"].as_str().unwrap() {
                "parseResponse" => (
                    fx["args"]["errorPrefix"].as_str().unwrap(),
                    fx["args"]["returnKey"].as_str(),
                ),
                _ => ("API", None),
            };

            let (_http, response) = respond(status, fx["fake_response"]["body"].as_str().unwrap()).await;
            match (parse_response(&response, prefix, key), fx["error"].as_object()) {
                (Ok(result), None) => assert_eq!(result, fx["result"], "{name}"),
                (Err(err), Some(expected)) => match expected["class"].as_str().unwrap() {
                    "TypeError" => assert!(matches!(err, Error::UnexpectedResponse(_)), "{name}"),
                    class => {
                        assert_eq!(class, "WayForPayException", "{name}");
                        assert_eq!(err.to_string(), expected["message"].as_str().unwrap(), "{name}");
                        assert_eq!(
                            err.reason_code().map(|code| json!(code as i64)).unwrap_or(Value::Null),
                            expected["reason_code"],
                            "{name}"
                        );
                        assert_eq!(err.response_data(), expected["response_data"], "{name}");
                    }
                },
                (outcome, expected) => panic!("{name}: got {outcome:?}, fixture error {expected:?}"),
            }
        }
    }
}
