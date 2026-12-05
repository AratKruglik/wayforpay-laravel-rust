# 2. `purchase()` returns an HTML form, not a URL

Ported from PHP ADR-0002.

## Context

WayForPay's hosted payment page (`https://secure.wayforpay.com/pay`) accepts the signed payment fields as a form POST. A redirect URL with a query string does not work, so a method that starts a browser-side payment cannot return a link.

## Alternatives Considered

### 1. Return a redirect URL with query parameters

- **Cons:** the hosted page requires POST, not GET.

### 2. Return only the form fields

- **Pros:** the application controls the markup.
- **Cons:** every caller has to build and auto-submit the form. This option stays available as `get_purchase_form_data()`.

### 3. Return a self-submitting HTML page (chosen)

- **Pros:** the string is a complete response body; the browser submits it without help.
- **Cons:** the structure of the page is fixed.

## Decision

`purchase()` returns the complete self-submitting HTML document as a `String`; `get_purchase_form_data()` returns the form fields as a `serde_json::Value` object. `hold()`/`get_hold_form_data()` (ADR 0007) and `verify()`/`get_verify_form_data()` (ADR 0009) follow the same pairing.

```rust
let html: String = WayForPay::purchase(&transaction, Some(return_url), Some(service_url)).await?;
let form_data: serde_json::Value = WayForPay::get_purchase_form_data(&transaction, None, None).await?;
```

Every value is escaped with `php::htmlspecialchars`, the port of `htmlspecialchars($value, ENT_QUOTES, 'UTF-8')`, so the HTML is byte-identical to PHP's (the fixtures in `tests/fixtures/forms` include Cyrillic text and quotes).

The service methods are synchronous because they do no I/O. The facade functions are async anyway, because `laravel::resolve` is (see ADR 0013).

## Consequences

- `return response(html)` is a complete payment redirect, as in PHP.
- All values are escaped, so product names with quotes or markup cannot break out of the form.
- `purchase()` returns a string where most operations return a `Value`, the same inconsistency as in PHP.
