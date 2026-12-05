# 11. The Rust type system replaces runtime type checks

## Context

The PHP package accepts untyped arrays where a list of `Product` objects is meant and checks the elements at run time:

- `Transaction::setProducts(array $products)` throws `InvalidArgumentException('All items must be instances of Product')` for any element that is not a `Product`.
- `WayForPayService::settle(.., ?array $products)` throws the same exception for a non-product item in `$products`.

The fixture `tests/fixtures/requests/settle_error_non_product.json`, which the PHP generator produced, records the second case.

## Decision

The list parameters are typed, so the check has no counterpart:

```rust
pub fn set_products(&mut self, products: Vec<Product>) -> &mut Self;
pub async fn settle(&self, order_reference: &str, amount: f64, currency: &str, products: Option<&[Product]>)
    -> Result<Value, Error>;
```

A `Vec<Product>` or `&[Product]` cannot hold anything but products, so "All items must be instances of Product" cannot happen and the package has no error for it. `add_product` takes a `Product` for the same reason.

The parity test `tests/requests_parity_test.rs` builds every request fixture through the typed API and compares the sent request. It lists `settle_error_non_product.json` in `UNREPRESENTABLE` and skips it; the `parseResponse` scenarios are skipped because the crate-private `http::parse_response` has its own unit tests. The test asserts the exact number of fixtures it checked, so a new fixture cannot slip past it unnoticed.

A related case where the input is representable is handled in code instead: a response whose `reason` is not a string, or a body that is not a JSON array or string, is `Error::UnexpectedResponse` (ADR 0015).

## Consequences

- One PHP test, `settle throws InvalidArgumentException when a products element is not a Product`, has no Rust counterpart, and its fixture is skipped by the parity test.
- Callers get the error at compile time instead of at run time.
- Callers who build products from untyped data (JSON, a form) convert each item with `Product::new`, which still validates name, price and count and returns `Error::InvalidArgument`.
- `Error` has no `From` impl for `laravel::Error`: that type already converts from any `std::error::Error`, so `?` works and a dedicated impl would overlap the blanket one.
