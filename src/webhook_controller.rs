//! Port of `Http/Controllers/WebhookController.php`.

use laravel::axum::extract::Request as RawRequest;
use laravel::container::Inject;
use laravel::http::{IntoResponse, Request, Response, StatusCode, header};
use serde_json::{Value, json};

use crate::Error;
use crate::php::json_encode;
use crate::service::WayForPayService;
use crate::service::webhook::{decode_webhook_payload, sapi_media_type};

/// Handles WayForPay's `serviceUrl` callback. Register it in the `api` group, which has no CSRF check:
///
/// ```text
/// route.post("/wayforpay/callback", wayforpay_laravel::webhook_controller);
/// ```
///
/// It takes the raw request because the `Request` extractor rejects an invalid JSON body with its own 400 before the
/// handler runs, while PHP treats such a body as empty and answers with the missing-field error.
pub async fn webhook_controller(service: Inject<WayForPayService>, request: RawRequest) -> laravel::Result<Response> {
    let content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();

    let (mut parts, body) = request.into_parts();
    // Only multipart needs the framework's parser; every other body is decoded from its bytes, which the framework
    // reads without parsing (and within the route's body limit) once it no longer sees a JSON content type.
    if sapi_media_type(&content_type) != "multipart/form-data" {
        parts.headers.remove(header::CONTENT_TYPE);
    }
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
