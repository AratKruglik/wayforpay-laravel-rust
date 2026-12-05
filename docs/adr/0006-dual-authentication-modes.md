# 6. Dual authentication modes (HMAC and `merchantPassword`)

Ported from PHP ADR-0006.

## Context

WayForPay authenticates its operations in two ways:

1. **HMAC-MD5 `merchantSignature`** for most operations (purchase, charge, refund, settle, status, invoices, P2P, verify, MMS) sent to `https://api.wayforpay.com/api` and `https://api.wayforpay.com/mms/`.
2. **The secret key as `merchantPassword`** for the recurring-payment API (`suspend_recurring`, `resume_recurring`, `remove_recurring`) at `https://api.wayforpay.com/regularApi`.

The API dictates this split; the Regular API does not accept an HMAC signature.

## Alternatives Considered

### 1. One authentication strategy

- **Cons:** impossible, the endpoints differ.

### 2. A separate service per mode

- **Cons:** splits related payment operations across types and adds wiring.

### 3. One service that branches internally (chosen)

- **Pros:** one API surface; the authentication mode is an implementation detail.

## Decision

`WayForPayService` handles both. HMAC operations compute `generate_for_*` and send through `send_request`. The three recurring operations go through `send_regular_request`, which puts `merchantPassword` (the configured secret key) into the JSON body and posts it to the Regular API URL.

## Consequences

- Callers use one service for everything.
- The secret key travels in the body of the recurring requests. That is WayForPay's protocol, protected only by TLS.
- If WayForPay moves the Regular API to HMAC, `send_regular_request` is the one place to change.
- The configuration keeps the secret key out of `Debug` output (`WayForPayConfig` and `SignatureGenerator` print `***`).
