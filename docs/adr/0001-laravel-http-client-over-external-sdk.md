# 1. Use the framework HTTP client instead of an external SDK

Ported from PHP ADR-0001.

## Context

WayForPay's own PHP SDK (`wayforpay/php-sdk`) carries a separate HTTP transport, which bypasses the framework's HTTP pipeline and its test fakes. The PHP package therefore sends every request through `Illuminate\Http\Client\Factory`. The Rust port has the same choice to make: talk to `https://api.wayforpay.com` through `laravel::http::client`, or bring a separate HTTP crate.

## Alternatives Considered

### 1. A separate HTTP crate (`reqwest` and the like)

- **Pros:** full control over the transport.
- **Cons:** an extra dependency tree next to the framework's own client; `client::fake()` could not intercept the requests, so every test would need its own server or mock layer; timeouts and middleware would follow a second configuration.

### 2. `laravel::http::client` (chosen)

- **Pros:** no extra dependency; `client::fake()` and `prevent_stray_requests()` work for every request the package sends; the framework's timeout and error types apply.
- **Cons:** couples the crate to Laravel for Rust (acceptable, since this is a Laravel package).

## Decision

All JSON requests go through one function, `http::post_json`, which sends the body with `client::post(url).body(php::json_encode(body), "application/json").accept_json().timeout(..)`. The body is encoded by the package's own `php::json_encode` and passed as raw bytes, so the bytes on the wire match PHP's `json_encode` (slashes and non-ASCII characters are escaped) and the parity fixtures can compare request bodies byte for byte. The timeout is `WAYFORPAY_TIMEOUT` (30 seconds by default).

Transport failures surface as `Error::Http` (see `src/error.rs`), the counterpart of the `ConnectionException` that Laravel raises, and are not wrapped in a WayForPay error.

## Consequences

### Positive

- Tests fake the gateway with `client::fake().with("api.wayforpay.com/api", ..)` and assert on the exact request body.
- The package depends only on `laravel-rust`, `serde`, `serde_json`, `hmac`, `md-5`, `async-trait`, `thiserror` and `regex`.

### Negative

- The crate cannot be used outside Laravel for Rust.
- Every WayForPay operation is implemented by hand and needs maintenance when the API changes.
