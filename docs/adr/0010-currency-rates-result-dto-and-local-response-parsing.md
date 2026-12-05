# 10. Currency rates: result type and local response parsing

Ported from PHP ADR-0010.

## Context

The `CURRENCY_RATES` response is unlike the other operations (wiki: <https://wiki.wayforpay.com/uk/view/1737715>):

1. Its keys are uppercase (`REASONCODE`, `REASON`, `RATESDATE`, `RATES`), while `parse_response` reads `reasonCode`. Fed this response, it would treat a failure as success.
2. A code the enum does not know, or no code at all, passes `parse_response` unchecked.
3. A non-JSON body is not a WayForPay error in the shared helper (ADR 0015).
4. The rates mix integers and floats (`26.45` and `192278` in one map).
5. `RATESDATE` can differ from the requested date: WayForPay returns the nearest available rates.

## Alternatives Considered

### 1. Teach `parse_response` the uppercase keys

- **Cons:** couples a shared helper to one operation's casing, and every other operation would pay for the extra check.

### 2. Return the raw `Value`

- **Cons:** leaks the uppercase keys and mixed number types to every caller.

### 3. A `CurrencyRates::from_response` constructor

- **Cons:** no DTO in the package parses API responses; they are built from normalized values, with parsing in the service.

## Decision

- `CurrencyRates::new(rates_date: i64, rates: Map<String, Value>) -> Result<Self, Error>` validates the invariants only (`rates_date > 0`, every key matches `^[A-Z]{3}\z`, every value is a finite, non-negative float, so an integer must be converted first, as PHP `is_float` demands) and exposes `rates_date()` and `rates()`.
- `WayForPayService::get_currency_rates(order_date, currency)` does not call `parse_response`. It validates the input, builds and signs the payload, and parses the response locally in `parse_currency_rates_response` and `build_currency_rates`. It reads `REASONCODE`/`REASON` first and falls back to `reasonCode`/`reason`. Normalization (uppercase keys, integer rates as floats, filtering to the requested currency) happens before the DTO is built.

| Case | Behavior |
|---|---|
| `currency` requested but absent from `RATES` | empty map, no error |
| `RATES` absent or `null` | empty map |
| `RATES` present but not an object | `Error::WayForPay` |
| `RATESDATE` absent, non-numeric or <= 0 | `Error::WayForPay` |
| any reason code other than 1100, or none | `Error::WayForPay` |
| `currency` in any letter case | accepted, sent and filtered in uppercase |
| `currency` not exactly three letters (a trailing newline counts) | `Error::InvalidArgument`, nothing sent |
| non-positive `order_date` | `Error::InvalidArgument`, nothing sent |
| non-JSON 200 body | `Error::WayForPay` |

- A response that `CurrencyRates::new` rejects, or that holds a number serde_json cannot read (`1e400`, which PHP decodes to INF), becomes `Error::WayForPay` with the message `Malformed currency rates response`, and its `source()` is the `Error::InvalidArgument` that stands for the one PHP passes to `WayForPayException` as `previous`.
- `generate_for_currency_rates` signs `[merchantAccount, orderDate]` only; the currency is never signed.
- WayForPay does not sign the response. Trust rests on TLS alone, unlike webhooks.

## Consequences

- `parse_response` and every operation that uses it are untouched.
- Callers get one uniform float map whatever WayForPay sent. In Rust the map values are `serde_json::Value` numbers (always floats), because `serde_json::Map<String, Value>` is the map type of the package; read them with `as_f64()`.
- The format of a non-1100 response is undocumented, so both key casings are read; neither has been checked against a live sandbox call.
- Caching is left to the application.
