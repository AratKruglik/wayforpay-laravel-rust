# 7. Two-phase holds via dedicated `hold*` methods

Ported from PHP ADR-0007.

## Context

A hold (AUTH) freezes funds on a card without capturing them. A later SETTLE captures some or all of the frozen amount; a REFUND releases it. The widget path (`purchase`, `get_purchase_form_data`) sends no `merchantTransactionType`, and `charge` always sends `SALE`. A hold needs `merchantTransactionType=AUTH` and a `holdTimeout`.

Neither field is signed, so adding them touches no `generate_for_*` method. `WayForPayService::prepare_transaction_data` is shared by `purchase`, `get_purchase_form_data`, `create_invoice` and every charge, so a hold-only field has to be introduced without leaking into the other operations.

## Alternatives Considered

### 1. A mode parameter on `purchase`/`charge`

- **Cons:** every caller passes a mode they never use, and the guard against a stray `holdTimeout` is harder to reason about. Dedicated methods make the intent visible at the call site.

### 2. Register the in-flight reason codes 5100, 5105 and 1131 without an `is_pending()` predicate

- **Cons:** `parse_response` treats a code outside the enum as no error. Registering the codes without the predicate would turn these legitimate in-flight codes into errors.

### 3. Make the guard read the resolved hold timeout

- **Cons:** the resolved value also falls back to `WAYFORPAY_HOLD_TIMEOUT`. A guard on it would reject every plain purchase as soon as the environment variable is set.

## Decision

- New methods: `hold`, `get_hold_form_data`, `hold_charge` and `cancel_hold`, the last one an alias of `refund` with the default comment `"Hold cancelled"`.
- `prepare_transaction_data(transaction, is_hold)` is the single place where `holdTimeout` is injected (`is_hold == true`) and guarded (`is_hold == false`):

  ```rust
  let hold_timeout = if is_hold {
      self.resolve_hold_timeout(transaction)?
  } else if transaction.hold_timeout().is_some() {
      return Err(Error::InvalidArgument(HOLD_TIMEOUT_NOT_ALLOWED_MESSAGE.to_string()));
  } else {
      None
  };
  ```

  The guard reads the transaction's own field, never the resolved value (Alternative 3).
- `merchantTransactionType=AUTH` is added after the signature is generated, because it is not signed.
- `ReasonCode` gains `TransactionInProcessing` (1131), `Wait3dsData` (5100) and `WaitingAmountConfirm` (5105) with `is_pending()`, and `parse_response` skips both successful and pending codes.
- `settle(order_reference, amount, currency, products: Option<&[Product]>)` sends `productName`, `productPrice` and `productCount` when the slice is not empty. The package does not check that the products add up to `amount`, or that `amount` is within the AUTH amount: it keeps no state about the hold, and WayForPay rejects a mismatch with a non-success reason code. Passing something other than products is impossible in Rust (ADR 0011).
- The resolved hold timeout must be between 60 and 1728000 seconds, whether it comes from the transaction or from `WAYFORPAY_HOLD_TIMEOUT`; otherwise the call fails with `Error::InvalidArgument` at call time, not at startup.

## Consequences

- Hold creation and finalization are explicit and discoverable: `hold`, `get_hold_form_data`, `hold_charge`, `settle`, `cancel_hold`.
- The guard and the injection live in one function, so they cannot disagree.
- `SignatureGenerator` is unchanged for holds.
- Accepted risks, as in PHP: the widget path's fixed `orderTimeout` window may interact with a long `holdTimeout`; WayForPay does not document one specific synchronous `transactionStatus` after a hold, so use `TransactionStatus::is_hold()`; `cancel_hold` on a settled transaction performs a real refund.
