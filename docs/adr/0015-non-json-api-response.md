# 15. Non-JSON API responses

## Context

PHP `HandlesApiResponse::parseResponse()` returns `$response->json()` and declares the return type `array|string`. The file uses `declare(strict_types=1)`, so a body that decodes to `null` (HTML, an empty body, invalid JSON) or to a JSON number, boolean or `null` makes PHP throw `TypeError`, not `WayForPayException`. The same happens when `returnKey` selects a value that is not an array or a string, and when `reasonCode` is present but `reason` is not a string. The fixture `check_status_error_non_json_body.json` records this.

## Decision

`Error::UnexpectedResponse(String)` is the Rust counterpart of that `TypeError`. It is not a WayForPay exception: `is_wayforpay_exception()` is `false`, `reason_code()` is `None` and `response_data()` is `{}`. The message is `{error_prefix} response is not a JSON array or string`; PHP's own engine message names PHP classes and is not copied.

`parse_response` follows PHP's rules: an array or object is returned as is, a JSON string is returned as `Value::String`, and any other body is `UnexpectedResponse`. `reasonCode` is read with PHP's `(int)` cast (`php::to_php_int`), so `"1101"` and `1101.9` behave like `1101`.

## Consequences

- Callers that catch `WayForPayException` in PHP and let `TypeError` escape can do the same with `is_wayforpay_exception()`.
- A body that is a JSON scalar fails the same way as an HTML body, as it does in PHP.
