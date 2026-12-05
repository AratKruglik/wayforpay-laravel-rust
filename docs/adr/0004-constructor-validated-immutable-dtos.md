# 4. Constructor-validated domain objects

Ported from PHP ADR-0004.

## Context

Payment objects (transactions, products, clients, cards) become fields of a request to an external API, so an invalid value has to fail before the request leaves the process. PHP 8.2 `readonly` classes with validating constructors give immutable, always-valid objects; Rust has no constructors with named arguments and no exceptions, so the shape of the port changes.

## Alternatives Considered

### 1. Plain `serde_json::Value` objects

- **Cons:** no type checking, no autocompletion, validation happens elsewhere or never.

### 2. Public fields and a separate `validate()` call

- **Cons:** an invalid value can exist and be passed on; callers can forget the call.

### 3. A builder with a final `build()`

- **Cons:** more code and mutable state between construction and `build()`.

### 4. A validating `new` returning `Result` over private fields (chosen)

- **Pros:** an existing value is always valid; fields are private and read through getters, so nothing can mutate a valid value into an invalid one.
- **Cons:** long argument lists.

## Decision

Every DTO has `new(..) -> Result<Self, Error>` that runs the PHP `validate()` checks in the same order and returns `Error::InvalidArgument` with the PHP message. Types with many optional fields take a plain struct with `Default`, which stands in for PHP's named arguments:

```rust
let transaction = Transaction::new(TransactionInit {
    order_reference: "ORDER_1".into(),
    amount: 100.5,
    currency: "UAH".into(),
    order_date: 1415379863,
    ..Default::default()
})?;
```

`Transaction`, `Client`, `AccountTransfer`, `Partner`, `Merchant` and `CompensationCard` use an `*Init` struct; `Product`, `Card`, `CardToken` and `CompensationAccount` take positional arguments.

| Type | Validations |
|------|-------------|
| `Transaction` | order reference non-empty and at most 64 characters; amount > 0; currency one of UAH, USD, EUR, PLN, GBP; order date > 0; optional fields checked when present; `hold_timeout` between 60 and 1728000 |
| `Product` | name non-empty and at most 255 characters; price >= 0; count >= 1 |
| `Client` | email format; phone, country and name length rules |
| `Card` | card number 13 to 19 digits with a Luhn check; month 01 to 12; two-digit year; CVV of 3 or 4 digits; holder name length |

The patterns are the PHP regular expressions translated for the `regex` crate, including PCRE's rule that `$` matches before one trailing newline (`tests/fixtures/filters.json` records PHP's results for those inputs). `Debug` output of a card, a compensation card or account, a card token, an account transfer, a partner and a merchant masks the sensitive values like PHP's `__debugInfo()`; a `Client` prints its email, phone and address, as PHP does not mask them either.

## Consequences

- An invalid object cannot exist, and the error appears where the object is built.
- `Transaction::add_product` and `set_products` mutate the product list, which PHP allows too; `get_products()` returns an error when the list is empty.
- Validation is stricter than the gateway in places (Luhn on cards), as in PHP.
