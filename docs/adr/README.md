# Architecture Decision Records

This directory holds the Architecture Decision Records (ADRs) of the `wayforpay-laravel` crate, the Rust port of the PHP package [`aratkruglik/wayforpay-laravel`](https://github.com/AratKruglik/wayforpay-laravel) 3.2.0.

ADRs 0001 to 0010 are the PHP package's decisions, restated for the Rust code. ADRs 0011 to 0015 record decisions that exist only in the port.

## Index

| ADR | Title | Status |
|-----|-------|--------|
| [ADR-0001](0001-laravel-http-client-over-external-sdk.md) | Use the framework HTTP client instead of an external SDK | Accepted |
| [ADR-0002](0002-purchase-returns-html-form.md) | `purchase()` returns an HTML form, not a URL | Accepted |
| [ADR-0003](0003-operation-specific-signature-generator.md) | Operation-specific signature methods in a dedicated type | Accepted |
| [ADR-0004](0004-constructor-validated-immutable-dtos.md) | Constructor-validated domain objects | Accepted |
| [ADR-0005](0005-event-driven-webhook-processing.md) | Event-driven webhook processing with a signed acknowledgment | Accepted |
| [ADR-0006](0006-dual-authentication-modes.md) | Dual authentication modes (HMAC and `merchantPassword`) | Accepted |
| [ADR-0007](0007-two-phase-holds-via-dedicated-methods.md) | Two-phase holds via dedicated `hold*` methods | Accepted |
| [ADR-0008](0008-token-based-charging.md) | Token-based charging via `recToken` (merchant-initiated) | Accepted |
| [ADR-0009](0009-verify-is-a-browser-form-post.md) | `/verify` is a browser form-POST endpoint | Accepted |
| [ADR-0010](0010-currency-rates-result-dto-and-local-response-parsing.md) | Currency rates: result type and local response parsing | Accepted |
| [ADR-0011](0011-rust-type-system-replaces-runtime-type-checks.md) | The Rust type system replaces runtime type checks | Accepted |
| [ADR-0012](0012-queueable-callback-event.md) | Queueable callback event | Accepted |
| [ADR-0013](0013-install-command-instead-of-vendor-publish.md) | Install command instead of `vendor:publish` | Accepted |
| [ADR-0014](0014-client-ip-via-request-context.md) | Client IP via the request context | Accepted |
| [ADR-0015](0015-non-json-api-response.md) | Non-JSON API responses | Accepted |

## ADR format

Each ADR has a title, a **Context** (the forces at play), the **Alternatives Considered** where there were real alternatives, the **Decision**, and the **Consequences**. ADRs ported from PHP name their PHP number in the first line.
