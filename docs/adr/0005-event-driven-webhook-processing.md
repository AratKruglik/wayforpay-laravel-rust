# 5. Event-driven webhook processing with a signed acknowledgment

Ported from PHP ADR-0005.

## Context

WayForPay posts payment status updates to the merchant's `serviceUrl`. The merchant has to check that the call is authentic, process the status, and answer with a signed acknowledgment; without it WayForPay retries. The package must verify and acknowledge, and leave the business logic to the application.

## Alternatives Considered

### 1. A registered callback

- **Cons:** one handler; no queueing; does not use the framework's event system.

### 2. A trait the application implements

- **Cons:** rigid; one implementation per application.

### 3. A framework event (chosen)

- **Pros:** any number of listeners; queued listeners handle slow work; testable with the event fake.
- **Cons:** the application has to know the event type.

## Decision

1. `http::handlers::webhook::handle` (an async handler the application mounts, see the README) decodes the body and calls `WayForPayService::handle_webhook`.
2. `handle_webhook` checks the required fields (`merchantAccount`, `orderReference`, `transactionStatus`, `merchantSignature`).
3. It verifies the signature with `SignatureGenerator::generate_for_service_url` and a constant-time comparison.
4. It dispatches `WayForPayCallbackReceived { data }` with the decoded payload (ADR 0012).
5. It returns `{orderReference, status: "accept", time, signature}`.

The handler answers 403 with `{"status":"error","message":"Invalid signature"}` for a signature mismatch and 400 for any other WayForPay error, like the PHP controller. The body is decoded from the raw bytes (ADR 0009). The handler takes the raw request because the `Request` extractor would reject an invalid JSON body with its own 400, while PHP treats such a body as empty and answers with the missing-field error; decoding the raw bytes also keeps input middleware such as `TrimStrings` from changing the signed values. A handler of your own that takes a `Request` gets the same raw bytes except for a multipart body, which the framework has already parsed: its fields then come from the framework input, after `TrimStrings` and `ConvertEmptyStringsToNull`.

```rust
#[listener]
async fn on_payment(event: Event<WayForPayCallbackReceived>) {
    if event.data["transactionStatus"] == "Approved" { /* update the order */ }
}
```

## Consequences

- The package owns security and protocol; the application owns the business logic.
- Several listeners can react independently, and `#[listener(queued)]` listeners work (ADR 0012).
- The payload is a `serde_json::Value`, not a typed struct, so the application interprets the fields.
- PHP lets a listener's exception propagate out of `handleWebhook`. A WayForPay error returned by a listener gets the same 400 or 403 as one the package raises, and any other listener error goes to the application's error handler (ADR 0012). The acknowledgment is built only after all inline listeners have run, so WayForPay gets no acknowledgment when an inline listener fails.
