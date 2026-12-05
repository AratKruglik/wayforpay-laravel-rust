# 3. Operation-specific signature methods in a dedicated type

Ported from PHP ADR-0003.

## Context

WayForPay authenticates requests with an HMAC-MD5 signature over an ordered list of fields, and the list differs for every operation: purchase signs the product arrays, refund signs four scalars, check status signs two. A different order gives a different hash and the API rejects the request.

## Alternatives Considered

### 1. One generic method with a field-order table

- **Cons:** the order lives in a lookup next to the call site; array fields (products) need special cases; a wrong order fails silently.

### 2. Signature code inside the service

- **Cons:** mixes HTTP and business logic with cryptography; the signature cannot be tested without the service.

### 3. A dedicated `SignatureGenerator` with one method per operation (chosen)

- **Pros:** each method is a readable specification of one operation's field order; each is testable alone.
- **Cons:** the method count grows with the API.

## Decision

`SignatureGenerator` (`src/signature.rs`) holds the secret key and offers:

- `generate(&self, params: &[Value]) -> String`: joins the values with `;` using PHP's string conversion (`php::to_php_string`, `php::implode`) and returns the lowercase hex HMAC-MD5 (the `hmac` and `md-5` crates).
- `verify(&self, params: &[Value], signature: &str) -> bool`: compares in constant time and accepts only lowercase hex, like PHP's `hash_equals` against `hash_hmac`'s output. An empty or whitespace-only key never verifies, a deliberate deviation from PHP (fail closed).
- One `generate_for_*` method per operation (`generate_for_purchase`, `generate_for_refund`, `generate_for_charge`, `generate_for_service_url`, the MMS ones and so on), each taking the request as a `serde_json::Map` and picking the fields in the documented order.
- `generate_response_signature(order_reference, status, time)` for the webhook acknowledgment.

Its `Debug` output hides the secret key. A field missing from the map counts as PHP's `null` (an empty string in the signature).

## Consequences

- The field order of each operation is explicit and checked against `tests/fixtures/signatures.json`, recorded from the PHP package.
- Fields that WayForPay does not sign (`merchantTransactionType`, `holdTimeout`, `recToken`) never reach the generator, so adding them to a request cannot change a signature (ADR 0007, ADR 0008).
- Duplicated field lists across methods are intentional: each operation has its own list in the WayForPay documentation.
