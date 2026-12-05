# 8. Token-based charging via `recToken` (merchant-initiated)

Ported from PHP ADR-0008.

## Context

`charge` and `hold_charge` take a `Card` with the raw number and CVV. A merchant that saved a `recToken` (from a `regularMode` transaction or from card verification) can charge or hold that card without the cardholder and without handling the card number, which keeps the application out of PCI DSS scope for this path. The business driver is a hold placed at a moment the application chooses, for example 24 hours before a booked event.

### Does WayForPay support AUTH with `recToken`?

WayForPay's documentation has no direct statement. Three documented facts imply it: on the CHARGE page `merchantTransactionType` is required with values `SALE` and `AUTH`; on the same page `recToken` is documented as the alternative to the card fields; and the tokenization page describes token withdrawal or "blocking" of funds, and blocking corresponds to AUTH. Sources: <https://wiki.wayforpay.com/en/view/852194> and <https://wiki.wayforpay.com/en/view/852175>. This is an inference, not a confirmed combination, and no sandbox run was made. `hold_charge_with_token` ships as a working method, with that caveat repeated in the README; there is no code path that turns AUTH into SALE.

## Alternatives Considered

### 1. A closed enum over `Card` and `CardToken` versus an open trait

- **Pros of a trait:** an open, documented contract rather than an implicit one.
- **Cons:** it would expand the public API for one internal use site, and it would let third parties plug arbitrary payloads into a payment request. WayForPay presents CHARGE's payable as a closed choice ("card fields **or** `recToken`"), so an open abstraction is not justified by the domain.
- **Decision:** a private `Payable` enum with a `Card` and a `Token` variant, matching the package's pattern of thin public wrappers over one shared private method (`purchase`/`hold` over `build_purchase_form_data`; now `charge`, `hold_charge`, `charge_with_token` and `hold_charge_with_token` over `send_charge`).

### 2. `hold_charge_with_token` ships as a working method (Variant A) versus failing immediately (Variant B)

- **Pros of Variant B:** a safer default, since it never attempts an unconfirmed API combination and cannot silently downgrade to SALE.
- **Cons of Variant B:** it blocks the main business case, the AUTH hold on a saved card at a scheduled time. Without a working AUTH path with a token the primary scenario is undeliverable.
- **Decision:** Variant A, with the "inference, not direct quote" caveat carried into this Context section, this Decision and the README warning. Neither variant has a code path that replaces AUTH with SALE.

### 3. A nullable token parameter on `charge`/`hold_charge` instead of new methods

- **Pros:** no new public methods.
- **Cons:** WayForPay's CHARGE contract needs exactly one of the card fields or `recToken`. A signature with two optional payables would let the both-empty and both-set call sites compile and defer the error to run time, and every existing caller of `charge`/`hold_charge` would have to reason about a parameter it never uses. Rejected in favor of dedicated methods, following ADR 0007.

## Decision

- `CardToken::new(rec_token) -> Result<CardToken, Error>` validates the token (not blank after trimming, at most 255 characters, characters `A-Za-z0-9._:-` only) and `to_value()` returns exactly `{"recToken": ..}`. Its `Debug` output masks the token (first 6 and last 4 characters, fully masked at 10 characters or fewer).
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

### Negative / risks accepted

- **R-1 (unverified):** AUTH with `recToken` is inferred from the CHARGE parameter table, not confirmed by a direct WayForPay statement, and no sandbox run was made (see Context). Verify the combination against a WayForPay sandbox or test merchant account before production use.
- **R-2 (pre-existing, kept):** `generate_for_charge`'s card-path signature fields do not match the fields of WayForPay's documented CHARGE signature. The divergence comes from the PHP package and is kept on purpose for parity: changing it would break charges that work today, and the parity fixtures pin the current signature. It does not affect the token path, because a token payload has no `card` key, so its signature matches the documentation whatever the card path does.
- `clientIpAddress` is not sent from a queue or command with a real address: see the Decision above.
