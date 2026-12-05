# 8. Token-based charging via `recToken` (merchant-initiated)

Ported from PHP ADR-0008.

## Context

`charge` and `hold_charge` take a `Card` with the raw number and CVV. A merchant that saved a `recToken` (from a `regularMode` transaction or from card verification) can charge or hold that card without the cardholder and without handling the card number, which keeps the application out of PCI DSS scope for this path. The business driver is a hold placed at a moment the application chooses, for example 24 hours before a booked event.

### Does WayForPay support AUTH with `recToken`?

WayForPay's documentation has no direct statement. Three documented facts imply it: on the CHARGE page `merchantTransactionType` is required with values `SALE` and `AUTH`; on the same page `recToken` is documented as the alternative to the card fields; and the tokenization page describes token withdrawal or "blocking" of funds, and blocking corresponds to AUTH. Sources: <https://wiki.wayforpay.com/en/view/852194> and <https://wiki.wayforpay.com/en/view/852175>. This is an inference, not a confirmed combination, and no sandbox run was made. `hold_charge_with_token` ships as a working method, with that caveat repeated in the README; there is no code path that turns AUTH into SALE.

## Alternatives Considered

### 1. An open trait for the thing being charged

- **Cons:** it would let third parties plug arbitrary payloads into a payment request, and WayForPay's CHARGE contract is a closed choice: card fields or `recToken`.

### 2. A nullable token on `charge`/`hold_charge`

- **Cons:** both-none and both-set call sites would compile and fail at runtime. Dedicated methods follow the precedent of ADR 0007.

### 3. Dedicated methods over a closed `Payable` enum (chosen)

## Decision

- `CardToken::new(rec_token) -> Result<CardToken, Error>` validates the token (not blank after trimming, at most 255 characters, characters `A-Za-z0-9._:-` only) and `to_array()` returns exactly `{"recToken": ..}`. Its `Debug` output masks the token (first 6 and last 4 characters, fully masked at 10 characters or fewer).
- New methods `charge_with_token` (SALE) and `hold_charge_with_token` (AUTH) take a `&CardToken` and an optional service URL. With `charge` and `hold_charge` they delegate to one private `send_charge(transaction, Payable, is_hold, service_url)`, where `Payable` is a private enum with a `Card` and a `Token` variant. The merge order (payable, signature, client, service URL) is preserved, because the signature is computed after the payable fields and before the client fields.
- The hold-timeout guard and injection of ADR 0007 apply to the token methods unchanged.
- `HOLD_TIMEOUT_NOT_ALLOWED_MESSAGE` points to `hold_charge_with_token` and keeps the original text as its prefix.
- `SignatureGenerator` is unchanged: `recToken` is never signed, and `generate_for_charge` appends card fields only when the payload has a `card` key.
- `clientIpAddress` is sent only when the transaction has a `Client`, and `Client` has no IP field: the value is the IP of the current request (ADR 0014) or, with no request context (a queue or a command), `127.0.0.1`, like the PHP console. The package cannot send an address captured earlier. To send a meaningful address for fraud scoring, attach a `Client` and charge from a request.

## Consequences

- The primary hold-on-saved-card scenario is deliverable without PCI scope for the application.
- One new DTO and two thin methods; no duplicated payload code.
- The package stores no tokens, revokes none and deduplicates no charges: idempotency by `orderReference` and reconciliation with `check_status` after a timeout are the application's job.
- The `Payable` enum is private, so adding a payable later is a crate-internal change.
