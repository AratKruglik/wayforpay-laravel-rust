//! Port of `Http/Controllers/WebhookController.php`.

use laravel::axum::extract::Request as RawRequest;
use laravel::container::Inject;
use laravel::http::{IntoResponse, Request, Response, StatusCode, header};
use serde_json::{Value, json};

use crate::Error;
use crate::php::json_encode;
use crate::service::WayForPayService;
use crate::service::webhook::decode_webhook_payload;

/// Handles WayForPay's `serviceUrl` callback. Register it in the `api` group, which has no CSRF check:
///
/// ```text
/// route.post("/wayforpay/callback", wayforpay_laravel::webhook_controller);
/// ```
///
/// It takes the raw request because the `Request` extractor rejects an invalid JSON body with its own 400 before the
/// handler runs, while PHP treats such a body as empty and answers with the missing-field error.
///
/// Every body (JSON, form-urlencoded, multipart, anything else) is decoded from its raw bytes with PHP's rules, so
/// input middleware such as `TrimStrings` and `ConvertEmptyStringsToNull` never change the payload: padded and empty
/// strings reach the signature check and `WayForPayCallbackReceived` as sent. This matches the PHP fixtures, which
/// were recorded with those middleware disabled (the default Testbench kernel would otherwise run them globally).
/// Form and multipart bodies keep at most `SERVER_MAX_INPUT_VARS` fields (default 1000, PHP's `max_input_vars`).
///
/// Known differences from PHP:
/// - An array in a signature field (`amount[]=1`) gives 403 here; PHP 500s on the "Array to string conversion" warning.
/// - A listener that returns a WayForPay error surfaces as that framework error (`Error::Dispatch`), not PHP's 400.
/// - JSON nested deeper than 128 levels is undecodable here (serde_json); PHP's `json_decode` allows 512.
pub async fn webhook_controller(service: Inject<WayForPayService>, request: RawRequest) -> laravel::Result<Response> {
    let content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();

    let (mut parts, body) = request.into_parts();
    // Without a content type the framework reads the bytes within the route's body limit and parses nothing.
    parts.headers.remove(header::CONTENT_TYPE);
    let mut request = Request::from_http(laravel::axum::http::Request::from_parts(parts, body));
    request.load_input().await?;

    match service
        .handle_webhook(decode_webhook_payload(&request, &content_type))
        .await
    {
        Ok(response) => Ok(json_response(StatusCode::OK, &response)),
        Err(Error::SignatureMismatch(_)) => Ok(error_response(StatusCode::FORBIDDEN, "Invalid signature")),
        Err(error) if error.is_wayforpay_exception() => Ok(error_response(StatusCode::BAD_REQUEST, &error.to_string())),
        Err(Error::Dispatch(error)) => Err(error),
        Err(error) => Err(error.into()),
    }
}

fn error_response(status: StatusCode, message: &str) -> Response {
    json_response(status, &json!({"status": "error", "message": message}))
}

/// Laravel's `response()->json()` encodes with plain `json_encode`, escaping `/` and non-ASCII characters.
fn json_response(status: StatusCode, body: &Value) -> Response {
    laravel::axum::http::Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .body(json_encode(body))
        .expect("a status and a static header always build a response")
        .into_response()
}
