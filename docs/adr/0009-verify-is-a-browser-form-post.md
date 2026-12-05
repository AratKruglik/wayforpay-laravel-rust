# 9. `/verify` is a browser form-POST endpoint

Ported from PHP ADR-0009.

## Context

The first PHP `verifyCard()` posted JSON to `https://secure.wayforpay.com/verify` and looked for a `url` key in the response. That never worked: `/verify` renders a browser-side card lookup wizard (`lookupCard`), like `/pay`, and a server-side POST gets that wizard's HTML page. `returnUrl` (where the browser goes afterwards) and `serviceUrl` (where `recToken` is delivered by webhook) were never sent. Source: <https://wiki.wayforpay.com/en/view/852189>.

A second defect was fixed in the same PHP release: `$request->all()` corrupts a raw JSON webhook body that arrives without a JSON `Content-Type`, because PHP's form parser replaces `.` and spaces in field names with `_`.

## Alternatives Considered

### 1. Delete `verifyCard()`, keep a deprecation stub, or both

- **Chosen: both.** The method is not part of `WayForPayInterface` any more, so a contract-typed caller gets a compile error, and the concrete service keeps a deprecated stub that fails with a message naming the replacement, so a caller of the concrete type gets an actionable error.

### 2. Redact `recToken` and card data from `response_data` of a failed token lookup

- **Rejected.** The `reasonCode` branch of the same function already attaches the full body, and a redacting branch would make the two inconsistent. The known exposure of `recToken` in `response_data` stays open.

## Decision

- `get_verify_form_data(order_reference, return_url, service_url, currency)` builds and signs the payload (`merchantAccount`, `merchantDomainName`, `apiVersion`, `orderReference`, `amount = 0`, `currency`, `paymentSystem = lookupCard`, `returnUrl`, optional `serviceUrl`, `merchantSignature`). `verify(..)` renders it with the same auto-submit form as `purchase`, posting to the verify URL. A `currency` of `None` means `UAH`. URLs are validated like the purchase URLs, and the order reference and currency like a `Transaction`'s.
- `verify_card` survives on `WayForPayService` and the facade as a `#[deprecated]` function that returns `Error::Logic`; its `Ok` type is `Infallible`.
- `handle_webhook_request(&Request)` is the contract entry point for raw requests; `handle_webhook(Value)` stays for callers that already hold the decoded payload. The built-in controller decodes the body from the raw bytes following PHP's `decodeWebhookPayload` and its fallbacks, and treats an unparsable body as an empty payload, so the answer is the same missing-field error as in PHP.
- `SignatureGenerator` is unchanged: `generate_for_verify` signs five named keys.

## Consequences

- `verify()` and `get_verify_form_data()` follow the pattern of `purchase` and `hold`.
- A webhook with a decimal `amount` decodes correctly whatever the `Content-Type` header says.
- The shape of the Rust controller (raw request in, input middleware bypassed) is a consequence of this decision; the README lists the remaining differences.
