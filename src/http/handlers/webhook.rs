//! The handler of WayForPay's `serviceUrl` callback.

use laravel::axum::extract::Request as RawRequest;
use laravel::container::Inject;
use laravel::http::{IntoResponse, Request, Response, StatusCode, header};
use serde_json::{Value, json};

use crate::Error;
use crate::php::json_encode;
use crate::service::WayForPayService;
use crate::service::webhook::decode_webhook_payload;

/// Handles WayForPay's `serviceUrl` callback; mount it in the `api` group, which has no CSRF check (ADR 0005).
pub async fn handle(service: Inject<WayForPayService>, request: RawRequest) -> laravel::Result<Response> {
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
        Err(error) if error.is_wayforpay_error() => Ok(error_response(StatusCode::BAD_REQUEST, &error.to_string())),
        Err(Error::Dispatch(error)) => Err(error),
        Err(error) => Err(error.into()),
    }
}

fn error_response(status: StatusCode, message: &str) -> Response {
    json_response(status, &json!({"status": "error", "message": message}))
}

// Like Laravel's `response()->json()`, plain `json_encode` escapes `/` and non-ASCII characters.
fn json_response(status: StatusCode, body: &Value) -> Response {
    laravel::axum::http::Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .body(json_encode(body))
        .expect("a status and a static header always build a response")
        .into_response()
}
