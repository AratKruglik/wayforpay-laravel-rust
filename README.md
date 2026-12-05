# wayforpay-laravel

WayForPay payment gateway integration for Laravel for Rust (the `laravel-rust` crate on crates.io). It is a port of the PHP package [`aratkruglik/wayforpay-laravel`](https://github.com/AratKruglik/wayforpay-laravel) 3.2.0 and sends the same requests, signatures, webhook responses and error messages, except where [Differences from PHP](#differences-from-php) says otherwise. It uses the framework's HTTP client with no external SDK, validates its data transfer objects when they are built, signs requests with HMAC_MD5 and verifies webhooks.

Requires `laravel-rust` 0.2 and Rust 1.99 (edition 2024). Every facade function is `async`, so each example below uses `.await`.

## Table of Contents

- [Installation](#installation)
- [Configuration](#configuration)
- [Usage](#usage)
  - [Purchase (Widget)](#1-purchase-widget)
  - [Invoices](#2-invoices)
  - [Direct Charge (Host-to-Host)](#3-direct-charge-host-to-host)
  - [Recurring Payments](#4-recurring-payments)
  - [Refunds](#5-refunds)
  - [Holds (Two-Phase Payments)](#6-holds-two-phase-payments)
  - [Token-Based Charging (Merchant-Initiated)](#7-token-based-charging-merchant-initiated)
  - [P2P Credit (Payouts)](#8-p2p-credit-payouts)
  - [P2P Account Transfer](#9-p2p-account-transfer)
  - [Card Verification](#10-card-verification)
  - [Check Status](#11-check-status)
  - [Currency Rates](#12-currency-rates)
- [Errors](#errors)
- [Webhooks](#webhooks)
- [Marketplace Integration (MMS API)](#marketplace-integration-mms-api)
- [Testing](#testing)
- [Rust names](#rust-names)
- [Differences from PHP](#differences-from-php)
- [Parity with PHP](#parity-with-php)
- [Architecture decisions](#architecture-decisions)
- [License](#license)

---

## Installation

```bash
cargo add wayforpay-laravel
```

Register the service provider in `src/app.rs`:

```rust
use laravel::Application;

Application::configure().with_providers(|providers| {
    providers.add(wayforpay_laravel::WayForPayServiceProvider);
})
```

The provider reads its configuration from the environment, binds the services, registers the `wayforpay:install` command and appends a middleware that records the client IP (see [Differences from PHP](#differences-from-php)). Then add the environment variables to `.env.example`:

```bash
laravel wayforpay:install
```

## Configuration

`wayforpay:install` appends the variables below to `.env.example`, leaving any it already finds untouched, and never touches `.env`. Add your credentials to `.env`:

```env
WAYFORPAY_MERCHANT_ACCOUNT=your_merchant_login
WAYFORPAY_SECRET_KEY=your_secret_key
WAYFORPAY_MERCHANT_DOMAIN=your_domain.com
WAYFORPAY_HOLD_TIMEOUT=1728000
```

| Variable | Default | Meaning |
|---|---|---|
| `WAYFORPAY_MERCHANT_ACCOUNT` | empty | Merchant login |
| `WAYFORPAY_SECRET_KEY` | empty | Secret key for signatures and the recurring API; an empty or whitespace-only key rejects every webhook |
| `WAYFORPAY_MERCHANT_DOMAIN` | empty | Merchant domain name |
| `WAYFORPAY_TIMEOUT` | `30` | HTTP timeout in whole seconds |
| `WAYFORPAY_HOLD_TIMEOUT` | unset | Default `hold_timeout` in seconds for `hold()`, `hold_charge()` and the token hold, used when the transaction has none |
| `WAYFORPAY_DEBUG` | `false` | Read for parity with PHP, which never uses it either |

A hold timeout outside 60..1728000 (from the variable or from the transaction) surfaces as `Error::InvalidArgument` when `hold()` or `hold_charge()` is called, not at startup. The values of the variables are available as `wayforpay_laravel::config::WayForPayConfig`, a `laravel::config::Section`.

---

## Usage

Facades are associated functions of `WayForPay` and `Mms`. They resolve the service from the container, so call them inside a request, a job, a command or `app.scope(..)` in a test. Results are `serde_json::Value`, `String` (HTML) or `CurrencyRates`.

### 1. Purchase (Widget)

Generate a self-submitting HTML form that sends the user to the WayForPay checkout page.

> **Warning:** WayForPay sends the cardholder's browser back to `returnUrl` with an HTTP **POST**, not a GET. The route that handles `returnUrl` must accept POST and be exempt from CSRF verification, because the request comes from WayForPay, not from your application; otherwise the browser gets `405 Method Not Allowed`. This applies to every `returnUrl` used with `purchase()`, `hold()` and `verify()`.

```rust
use laravel::view::Html;
use wayforpay_laravel::WayForPay;
use wayforpay_laravel::domain::{Client, ClientInit, Product, Transaction, TransactionInit};

pub async fn pay() -> laravel::Result<Html> {
    let client = Client::new(ClientInit {
        name_first: Some("John".into()),
        name_last: Some("Doe".into()),
        email: Some("john@example.com".into()),
        phone: Some("+380501234567".into()),
        ..Default::default()
    })?;

    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "ORDER_1415379863".into(),
        amount: 100.50,
        currency: "UAH".into(),
        order_date: 1415379863,
        client: Some(client),
        payment_systems: Some("card;googlePay;applePay".into()),
        ..Default::default()
    })?;
    transaction.add_product(Product::new("T-Shirt", 100.50, 1)?);

    let html = WayForPay::purchase(
        &transaction,
        Some("https://myshop.com/payment/success"),
        Some("https://myshop.com/api/wayforpay/callback"),
    )
    .await?;

    Ok(Html::raw(html))
}
```

A `Transaction` needs at least one product when a request is built; otherwise the call fails with `Error::InvalidArgument`.

#### Custom form rendering

For an SPA or a custom front end, `purchase_form_data` returns the signed form fields:

```rust
let form_data = WayForPay::purchase_form_data(
    &transaction,
    Some("https://myshop.com/payment/success"),
    Some("https://myshop.com/api/wayforpay/callback"),
)
.await?;

let body = serde_json::json!({
    "form_action": "https://secure.wayforpay.com/pay",
    "form_data": form_data,
});
```

Submit it as a POST form from the browser, one hidden input per key; for array values (`productName`, `productPrice`, `productCount`) repeat the input as `key[]`.

### 2. Invoices

Generate a payment link to send by email or messenger.

```rust
let response =
    WayForPay::create_invoice(&transaction, Some("https://myshop.com/success"), None).await?;
let invoice_url = response["invoiceUrl"].as_str();

WayForPay::remove_invoice("ORDER_123").await?;
```

### 3. Direct Charge (Host-to-Host)

> **Warning:** Requires PCI DSS compliance when handling raw card data server-side.

For the AUTH (hold) variant, see [Creating a hold host-to-host](#creating-a-hold-host-to-host).

```rust
use wayforpay_laravel::domain::Card;
use wayforpay_laravel::enums::ReasonCode;

let card = Card::new("4111111111111111", "12", "25", "123", Some("JOHN DOE".into()))?;

let response = WayForPay::charge(&transaction, &card, None).await?;

let code = response["reasonCode"].as_i64().and_then(ReasonCode::try_from_i64);
if code.is_some_and(|code| code.is_success()) {
    // Payment successful
}
```

The client IP sent with a charge is the request's IP; see [Differences from PHP](#differences-from-php).

### 4. Recurring Payments

Create a subscription by passing regular payment parameters during the initial purchase:

```rust
let transaction = Transaction::new(TransactionInit {
    order_reference: "SUB_123".into(),
    amount: 100.00,
    currency: "UAH".into(),
    order_date: 1415379863,
    regular_mode: Some("monthly".into()),
    regular_amount: Some(100.00),
    date_next: Some("25.05.2025".into()),
    date_end: Some("25.05.2026".into()),
    ..Default::default()
})?;
```

Manage existing subscriptions:

```rust
WayForPay::suspend_recurring("SUB_123").await?;
WayForPay::resume_recurring("SUB_123").await?;
WayForPay::remove_recurring("SUB_123").await?;
```

### 5. Refunds

```rust
WayForPay::refund("ORDER_123", 50.00, "UAH", "Customer return").await?;
```

### 6. Holds (Two-Phase Payments)

A hold (AUTH) freezes funds on the customer's card without capturing them. You create the hold first, then either **settle** it (capture some or all of the frozen amount) or **cancel** it (release the funds). Typical uses are bookings that need confirmation before charging, rental deposits, and flows where the final amount is known only after the AUTH step. See the [WayForPay wiki](https://wiki.wayforpay.com/view/852113) for the API contract.

`hold_timeout` controls how long WayForPay keeps the hold active:

| | Value |
|---|---|
| Unit | seconds |
| Default | `1728000` (20 days) |
| Minimum | `60` |
| Maximum | `1728000` |

```rust
let mut transaction = Transaction::new(TransactionInit {
    order_reference: "HOLD_1415379863".into(),
    amount: 100.50,
    currency: "UAH".into(),
    order_date: 1415379863,
    hold_timeout: Some(7 * 86400),
    ..Default::default()
})?;
transaction.add_product(Product::new("Booking deposit", 100.50, 1)?);
```

> **Warning:** 3DS is not supported for holds. If `merchantTransactionSecureType=3DS` is used, WayForPay returns `InProcessing` with `reasonCode` 5100 and requires a `COMPLETE_3DS` follow-up call that this package does not implement. `hold_charge()` always runs in `AUTO` mode. Check `ReasonCode::is_pending()` on the response before treating it as final.

> **Warning:** Without a `settle()` call, WayForPay auto-cancels the hold within up to 21 calendar days. `hold_timeout` caps at 20 days (1728000 seconds) and cannot extend the window past that.

> **Warning:** Holds are **incompatible** with installment payment systems (`payParts`, `payPartsMono`, `payPartsPrivat`, ...). For those, the bank pays the merchant immediately and collects from the buyer in instalments, so there is nothing to freeze. Use `purchase()` and `refund()` instead.

> **Warning:** On the widget path, `merchantTransactionType` and `holdTimeout` are **not** part of the HMAC signature, so a determined client can change them in the browser before submitting the form. Never base fulfilment (shipping goods, granting access) on the synchronous response or on the assumption that the submitted values were honoured. Rely on the `transactionStatus` of the signed webhook or `check_status()`.

A transaction that carries `hold_timeout` is rejected by `purchase()`, `purchase_form_data()`, `charge()`, `create_invoice()` and `charge_with_token()` with `Error::InvalidArgument`.

#### Creating a hold via widget

```rust
let html = WayForPay::hold(
    &transaction,
    Some("https://myshop.com/payment/success"),
    Some("https://myshop.com/api/wayforpay/callback"),
)
.await?;
```

The form sends `merchantTransactionType=AUTH` and `holdTimeout` in addition to the purchase fields. For custom rendering use `hold_form_data()` the same way as `purchase_form_data()`.

#### Creating a hold host-to-host

> **Warning:** Requires PCI DSS compliance when handling raw card data server-side.

```rust
use wayforpay_laravel::enums::ReasonCode;

let response = WayForPay::hold_charge(&transaction, &card, None).await?;

let code = response["reasonCode"].as_i64().and_then(ReasonCode::try_from_i64);
if code.is_some_and(|code| code.is_pending()) {
    // AUTH is still in progress (WAIT_3DS_DATA, TRANSACTION_IN_PROCESSING): not final yet
} else if code.is_some_and(|code| code.is_success()) {
    // AUTH accepted synchronously: the hold is in place
}
```

Neither branch replaces the webhook: confirm the final state through the signed webhook or `check_status()`.

#### Settling a hold

Capture the full authorized amount:

```rust
WayForPay::settle("HOLD_123", 100.50, "UAH", None).await?;
```

Capture a partial amount; the remainder is released to the customer:

```rust
WayForPay::settle("HOLD_123", 60.00, "UAH", None).await?;
```

Attach line items:

```rust
let products = [Product::new("Booking deposit", 60.00, 1)?];
WayForPay::settle("HOLD_123", 60.00, "UAH", Some(&products)).await?;
```

The package does **not** check that the sum of `price * count` equals `amount`, or that `amount` is within the original AUTH amount. WayForPay checks both and rejects a mismatch with a non-success `reasonCode`, which surfaces as `Error::WayForPay`.

#### Cancelling a hold

> **Warning:** `cancel_hold()` is not a safe no-op. On an already settled transaction it performs a **real refund** of captured funds, because it is the same `REFUND` operation. Verify that the transaction is still held (`check_status()` and `TransactionStatus::is_hold()`) before calling it.

```rust
WayForPay::cancel_hold("HOLD_123", 100.50, "UAH", None).await?;
WayForPay::cancel_hold("HOLD_123", 100.50, "UAH", Some("Duplicate order")).await?;
```

`comment: None` sends `"Hold cancelled"`, PHP's default.

#### Hold statuses and lifecycle

| Status | Meaning |
|---|---|
| `WaitingAuthComplete` | Hold created, awaiting settle or cancellation |
| `WaitingAmountConfirm` | Awaiting amount confirmation (also used outside holds) |
| `Approved` | Settled (captured) or otherwise completed |
| `Expired` | Auto-cancelled without a `settle()` call |
| `Refunded` | Cancelled with `cancel_hold()` or `refund()` |

```rust
use laravel::event::{Event, listener};
use wayforpay_laravel::enums::TransactionStatus;
use wayforpay_laravel::events::WayForPayCallbackReceived;

#[listener]
async fn track_holds(event: Event<WayForPayCallbackReceived>) {
    let status = event.data["transactionStatus"]
        .as_str()
        .and_then(TransactionStatus::try_from_str);

    if status.is_some_and(|status| status.is_hold()) {
        // The hold is still open: neither settled nor cancelled
    }
}
```

The synchronous `transactionStatus` right after creating a hold is not guaranteed by WayForPay's documentation to be one specific value; use `is_hold()` instead of matching a single status.

### 7. Token-Based Charging (Merchant-Initiated)

Charge or hold a previously saved card through WayForPay's `recToken`, **without the cardholder present**, at any moment your application chooses, for example exactly 24 hours before a booked event. This differs from `regular_mode` subscriptions (§4), where WayForPay owns the schedule.

> **Warning:** WayForPay's public documentation does not explicitly say that `merchantTransactionType=AUTH` may be combined with `recToken`. Support for `hold_charge_with_token()` is inferred from the CHARGE parameter table (see [ADR 0008](docs/adr/0008-token-based-charging.md)), not from confirmation of this combination. **Verify it against a WayForPay sandbox or test merchant account before relying on it in production.**

Unlike [Direct Charge](#3-direct-charge-host-to-host) and [Creating a hold host-to-host](#creating-a-hold-host-to-host), token-based charging does **not** require PCI DSS compliance: the card number never passes through your application. The cardholder's consent to future charges must be obtained by your application when the token is created (during `regular_mode` setup or `verify()`); the package neither tracks nor enforces it.

```rust
use wayforpay_laravel::domain::CardToken;

let token = CardToken::new(saved_rec_token)?;

// SALE: immediate withdrawal
let response = WayForPay::charge_with_token(&transaction, &token, None).await?;

// AUTH: hold funds, to be settled later with settle()
let mut hold_transaction = Transaction::new(TransactionInit {
    order_reference: "HOLD_1415379863".into(),
    amount: 100.50,
    currency: "UAH".into(),
    order_date: 1415379863,
    hold_timeout: Some(7 * 86400),
    ..Default::default()
})?;
hold_transaction.add_product(Product::new("Booking deposit", 100.50, 1)?);

let response = WayForPay::hold_charge_with_token(&hold_transaction, &token, None).await?;
WayForPay::settle(hold_transaction.order_reference(), 100.50, "UAH", None).await?;
```

**Note:** token charges often run from a queue worker or a scheduled task, where no request is being handled. `clientIpAddress` is sent only when the transaction carries a `Client`; with no request context it is `127.0.0.1`. To send a meaningful address for WayForPay's fraud scoring, attach a `Client` and charge from a request, or accept the fallback.

**Note:** use a unique `order_reference` for every charge attempt, and prefer `check_status()` over blindly retrying after a network timeout: WayForPay may have accepted the charge even though your process never saw the response.

`recToken` comes from a `regular_mode` transaction or from `verify()` and arrives unchanged in the `WayForPayCallbackReceived` event (see [Webhooks](#webhooks)). The package does not store tokens.

### 8. P2P Credit (Payouts)

Send funds from the merchant account to a recipient card:

```rust
WayForPay::p2p_credit("PAYOUT_001", 500.00, "UAH", "4111111111111111", None).await?;
```

The last argument is the optional `rec2Token`.

### 9. P2P Account Transfer

Transfer funds to a bank account (UAH only):

```rust
use wayforpay_laravel::domain::{AccountTransfer, AccountTransferInit};

let transfer = AccountTransfer::new(AccountTransferInit {
    order_reference: "TRANSFER_001".into(),
    amount: 1500.00,
    currency: "UAH".into(),
    iban: "UA213223130000026007233566001".into(),
    okpo: "12345678".into(),
    account_name: "FOP Ivanov I.I.".into(),
    description: Some("Payout for services".into()),
    service_url: Some("https://myshop.com/api/wayforpay/callback".into()),
    recipient_email: Some("recipient@example.com".into()),
    ..Default::default()
})?;

let response = WayForPay::p2p_account(&transfer).await?;
```

### 10. Card Verification

Verify a card by rendering an auto-submitting HTML form that opens WayForPay's `lookupCard` wizard in the cardholder's browser. No amount is charged or blocked.

> **Warning:** `verify()` returns an HTML form, not a URL, like [`purchase()`](#1-purchase-widget). WayForPay POSTs the browser back to `returnUrl` after the wizard and delivers `recToken` to `serviceUrl` by webhook, not in an HTTP response. There is no server-to-server way to call `/verify` and receive a token.

```rust
let html = WayForPay::verify(
    "VERIFY_ORDER_001",
    "https://myshop.com/verify/return",
    Some("https://myshop.com/api/wayforpay/callback"),
    None,
)
.await?;
```

The last argument is the currency; `None` means `UAH`. Use `verify_form_data()` for custom rendering, the way `purchase_form_data()` works for [purchase forms](#custom-form-rendering). `recToken` arrives through the webhook and can be used with [`charge_with_token()` and `hold_charge_with_token()`](#7-token-based-charging-merchant-initiated).

`verify_card()` is deprecated and always returns `Error::Logic`, as in PHP.

### 11. Check Status

```rust
let status = WayForPay::check_status("ORDER_123").await?;
let transaction_status = status["transactionStatus"].as_str();
```

### 12. Currency Rates

Fetch WayForPay's exchange rates for a date, optionally filtered to one currency.

```rust
let rates = WayForPay::currency_rates(1519885604, None).await?;

let rates_date: i64 = rates.rates_date();
let usd = rates.rates().get("USD").and_then(|rate| rate.as_f64());

let only_usd = WayForPay::currency_rates(1519885604, Some("usd")).await?;
```

1. `rates_date` can differ from the requested `order_date`: WayForPay returns the nearest available rates.
2. Each rate is the price of **1 unit of the currency in UAH**.
3. These are WayForPay's own rates, **not the official NBU exchange rate**.
4. The response is **not signed**, unlike webhooks; trust is limited to TLS.
5. If the requested currency is not in the response, `rates()` is empty and no error is returned.
6. Caching is up to your application: every call makes a live request.
7. An invalid `order_date` (not positive) or `currency` (not exactly three letters) gives `Error::InvalidArgument` and sends nothing; an API-level failure gives `Error::WayForPay`; a network failure gives `Error::Http`.

---

## Errors

Everything fails with `wayforpay_laravel::Error`, which converts into `laravel::Error` through `?`.

| Variant | PHP counterpart |
|---|---|
| `InvalidArgument(String)` | `InvalidArgumentException` |
| `Logic(String)` | `LogicException` (`verify_card()`) |
| `WayForPay { message, reason_code, response_data }` | `WayForPayException` |
| `SignatureMismatch(String)` | `SignatureMismatchException`, a subclass of `WayForPayException` |
| `UnexpectedResponse(String)` | `TypeError` from `parseResponse` for a body that is neither a JSON array nor a string ([ADR 0015](docs/adr/0015-non-json-api-response.md)) |
| `PhpWarning(String)` | `ErrorException` Laravel raises for "Array to string conversion" in a webhook |
| `Http(..)` | `ConnectionException` and the other transport errors |
| `Dispatch(..)` | an exception thrown by a listener of `WayForPayCallbackReceived` |
| `Container(..)` | a facade could not resolve its service, for example because the provider is not registered |

`error.is_wayforpay_error()` is true for `WayForPay` and `SignatureMismatch`, the two PHP `WayForPayException` cases. `error.reason_code()` returns the `ReasonCode` and `error.response_data()` the response body of a `WayForPay` error (`{}` for the others).

```rust
use wayforpay_laravel::Error;

match WayForPay::refund("ORDER_123", 50.00, "UAH", "Customer return").await {
    Ok(_) => {}
    Err(error) if error.is_wayforpay_error() => {
        let reason = error.reason_code();
        let data = error.response_data();
    }
    Err(error) => return Err(error.into()),
}
```

---

## Webhooks

The package verifies the signature and answers WayForPay with the signed acknowledgment.

**Option A: built-in handler with event dispatching**

Mount `http::handlers::webhook::handle` in the `api` route group, which has no CSRF check:

```rust
.with_routing(|routing, _| {
    routing.api(|route| {
        route.post("/wayforpay/callback", wayforpay_laravel::http::handlers::webhook::handle);
    });
})
```

The URL is then `/api/wayforpay/callback`. The handler answers 200 with the signed acknowledgment, 403 for an invalid signature and 400 for any other WayForPay error (a missing field, for example). Listen for the event:

```rust
use laravel::event::{Event, listener};
use wayforpay_laravel::events::WayForPayCallbackReceived;

#[listener]
async fn on_payment(event: Event<WayForPayCallbackReceived>) {
    if event.data["transactionStatus"] == "Approved" {
        // Update the order status
    }
}
```

Laravel discovers `#[listener]` functions in your application crate. `#[listener(queued)]` works too: the event is `Queueable` ([ADR 0012](docs/adr/0012-queueable-callback-event.md)). `event.data` is the decoded payload as WayForPay sent it, with JSON number types kept.

**Option B: manual handling in your own handler**

Use `handle_webhook_request(&request)` rather than decoding the body yourself: it reads the raw bytes with PHP's rules, so a body without a JSON `Content-Type` is not corrupted. The exception is a multipart body the framework has already parsed for your handler: its fields then come from the framework input, after any input middleware such as `TrimStrings`. A `Request` extractor also answers an invalid JSON body with the framework's 400 before `handle_webhook_request` runs ([ADR 0005](docs/adr/0005-event-driven-webhook-processing.md)).

```rust
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode, header};
use serde_json::json;
use wayforpay_laravel::{WayForPay, php};

pub async fn handle(request: Request) -> laravel::Result<Response> {
    match WayForPay::handle_webhook_request(&request).await {
        Ok(acknowledgment) => {
            Ok(([(header::CONTENT_TYPE, "application/json")], php::json_encode(&acknowledgment)).into_response())
        }
        Err(error) if error.is_wayforpay_error() => {
            Ok((StatusCode::BAD_REQUEST, Json(json!({"status": "error"}))).into_response())
        }
        Err(error) => Err(error.into()),
    }
}
```

`php::json_encode` escapes `/` and non-ASCII characters as PHP's `response()->json()` does; `Json` leaves them as they are, which WayForPay also parses. `WayForPay::handle_webhook(value)` takes an already decoded payload.

---

## Marketplace Integration (MMS API)

The MMS (Merchant Management System) API lets marketplace platforms manage sub-merchants and partners, set compensation (payout) methods and query balances. It is available through the `Mms` facade (alias `WayForPayMms`) or by resolving `MmsService`, or `dyn MmsApi`, from the container.

### Partner Management

#### Register a new partner

```rust
use wayforpay_laravel::Mms;
use wayforpay_laravel::domain::{
    CompensationAccount, CompensationCard, CompensationCardInit, Partner, PartnerInit,
};

// Option 1: compensation through a card
let partner = Partner::new(PartnerInit {
    partner_code: "PARTNER_001".into(),
    site: "https://partner-shop.com".into(),
    phone: "+380501234567".into(),
    email: "partner@example.com".into(),
    description: Some("Partner shop description".into()),
    compensation_card: Some(CompensationCard::new(CompensationCardInit {
        card_number: "4111111111111111".into(),
        exp_month: Some("12".into()),
        exp_year: Some("25".into()),
        cvv: Some("123".into()),
        holder_name: Some("PARTNER NAME".into()),
    })?),
    ..Default::default()
})?;

// Option 2: compensation through a bank account
let partner = Partner::new(PartnerInit {
    partner_code: "PARTNER_002".into(),
    site: "https://partner-shop.com".into(),
    phone: "+380501234567".into(),
    email: "partner@example.com".into(),
    compensation_account: Some(CompensationAccount::new(
        "UA213223130000026007233566001",
        "12345678",
        "FOP Partner Name",
        None,
    )?),
    ..Default::default()
})?;

// Option 3: compensation through a tokenized card
let partner = Partner::new(PartnerInit {
    partner_code: "PARTNER_003".into(),
    site: "https://partner-shop.com".into(),
    phone: "+380501234567".into(),
    email: "partner@example.com".into(),
    compensation_card_token: Some("card_token_from_wayforpay".into()),
    ..Default::default()
})?;

let response = Mms::add_partner(&partner).await?;
```

#### Query partner info

```rust
let info = Mms::partner_info("PARTNER_001").await?;
```

#### Update partner details

```rust
use serde_json::{Map, json};

let mut updates = Map::new();
updates.insert("phone".into(), json!("+380509876543"));
updates.insert("email".into(), json!("new-email@example.com"));
updates.insert("compensationCardToken".into(), json!("new_token"));

Mms::update_partner("PARTNER_001", &updates).await?;
```

### Merchant Management

#### Register a sub-merchant

```rust
use wayforpay_laravel::domain::{Merchant, MerchantInit};

let merchant = Merchant::new(MerchantInit {
    site: "https://sub-merchant.com".into(),
    phone: "+380501234567".into(),
    email: "merchant@example.com".into(),
    description: Some("Sub-merchant description".into()),
    compensation_card: Some(CompensationCard::new(CompensationCardInit {
        card_number: "4111111111111111".into(),
        ..Default::default()
    })?),
    ..Default::default()
})?;

let response = Mms::add_merchant(&merchant).await?;
```

#### Query merchant info

Needs the sub-merchant's account ID and secret key:

```rust
let info = Mms::merchant_info("sub_merchant_account", "sub_merchant_secret_key").await?;
```

### Balance and Reporting

```rust
let balance = Mms::merchant_balance(None).await?;

// With a date filter, dd.mm.yyyy
let balance = Mms::merchant_balance(Some("01.01.2026")).await?;
```

---

## Testing

Run the crate's own tests with `cargo test`.

In your application's tests, fake the gateway with the framework's HTTP fake and register the provider with test credentials:

```rust
use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::json;
use wayforpay_laravel::{WayForPay, WayForPayServiceProvider};

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(WayForPayServiceProvider);
        })
        .with_envs([
            ("WAYFORPAY_MERCHANT_ACCOUNT", "test_merch_n1"),
            ("WAYFORPAY_MERCHANT_DOMAIN", "www.market.ua"),
            ("WAYFORPAY_SECRET_KEY", "flk3409refn54t54t*FNJRET"),
        ])
        .create()
}

#[laravel::test(app = app)]
async fn refunds_an_order(app: Application) {
    let http: HttpFake = client::fake()
        .with(
            "api.wayforpay.com/api",
            client::response().json(json!({"transactionStatus": "Refunded", "reasonCode": 1100})),
        )
        .prevent_stray_requests();

    let response = app
        .scope(async || WayForPay::refund("ORDER_123", 50.00, "UAH", "Customer return").await)
        .await
        .unwrap();

    assert_eq!(response["transactionStatus"], "Refunded");
    http.assert_sent(|request| {
        let body: serde_json::Value = serde_json::from_slice(request.body()).unwrap();
        body["orderReference"] == "ORDER_123"
    });
}
```

`prevent_stray_requests()` makes a request that no fake matches fail the test, so nothing reaches the real gateway.

---

## Rust names

Most PHP names become their plain `snake_case` form (`chargeWithToken` → `charge_with_token`). These are the names that differ, following the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html) and the conventions of Laravel Rust:

| PHP | Rust | Why |
|---|---|---|
| `Contracts\WayForPayInterface` | `api::WayForPayApi` | Rust traits are plain nouns, without an `Interface` suffix |
| `Contracts\MmsServiceInterface` | `api::MmsApi` | Same; `Mms` is an acronym written as one word |
| `Http\Controllers\WebhookController` | `http::handlers::webhook::handle` | Laravel Rust routes to handler functions in `http::handlers` |
| `request()->ip()` | `http::middleware::CaptureClientIp` and `http::middleware::current_client_ip()` | Laravel Rust keeps middleware in `http::middleware` ([ADR 0014](docs/adr/0014-client-ip-via-request-context.md)) |
| `getPurchaseFormData` | `purchase_form_data` | No `get_` prefix on a method that builds a value |
| `getHoldFormData` | `hold_form_data` | Same |
| `getVerifyFormData` | `verify_form_data` | Same |
| `getCurrencyRates` | `currency_rates` | No `get_` prefix on a method that fetches a value |
| `Transaction::getProducts` | `Transaction::products` | No `get_` prefix on a getter |
| `CardToken::getRecToken` | `CardToken::rec_token` | Same |
| `ReasonCode::getDescription` | `ReasonCode::description` | Same |
| `WayForPayException::getReasonCode` / `getResponseData` | `Error::reason_code` / `Error::response_data` | Same |
| `WayForPayException::getPrevious` | `std::error::Error::source` | The standard trait method |
| `$e instanceof WayForPayException` | `Error::is_wayforpay_error` | Rust has errors, not exceptions |
| public readonly properties (`$transaction->orderReference`) | getters (`transaction.order_reference()`) | Fields stay private so the constructor's checks hold |
| `toArray` on every DTO | `to_value` | It returns a `serde_json::Value` object; a Rust array is something else |
| `assertValidCardNumber`, `assertValidCvv`, `assertValidExpMonth`, `assertValidExpYear`, `assertValidHolderName`, `assertValidEmail`, `assertValidPhone`, `assertValidUrl`, `assertValidCurrency`, `assertValidOrderReference` | `domain::validate::validate_card_number`, `validate_cvv`, `validate_exp_month`, `validate_exp_year`, `validate_holder_name`, `validate_email`, `validate_phone`, `validate_url`, `validate_currency`, `validate_order_reference` | They return a `Result`; an `assert_` function panics in Rust |
| `TransactionStatus::tryFrom`, `PartnerStatus::tryFrom`, `CompensationType::tryFrom` | `try_from_str` | A fallible conversion from a `&str` that returns an `Option`, like PHP's `tryFrom` |
| `ReasonCode::tryFrom` | `ReasonCode::try_from_i64` | Same, from an `i64` |
| enum `->value` | `as_str()` (`ReasonCode` casts with `as i64`) | A free borrowed view |
| `SignatureGenerator::generateForP2PCredit` | `SignatureGenerator::generate_for_p2p_credit` | `P2P` is one word, like `generate_for_p2p_account` |
| `Config/wayforpay.php` | `config::WayForPayConfig` | A configuration section struct |
| `vendor:publish --tag=wayforpay-config` | `wayforpay:install` | [ADR 0013](docs/adr/0013-install-command-instead-of-vendor-publish.md) |
| `new Transaction(orderReference: .., ..)` | `Transaction::new(TransactionInit { order_reference: .., .. })` | Rust has no named arguments; `Client`, `Partner`, `Merchant`, `AccountTransfer` and `CompensationCard` work the same way |
| exception classes | `Error` variants | See [Errors](#errors) |

---

## Differences from PHP

The port aims at the same wire behaviour. These are the places where it differs, with the reason. Items marked *unverified* are expected from the code or the framework but were not checked.

**API shape**

- **Async facades, no named arguments.** `laravel::resolve` is async, so every facade function is `async` and needs `.await`; there is no synchronous static call. PHP's named and default arguments become explicit `Option` arguments (`None` for "not given") and `*Init` structs with `..Default::default()` ([ADR 0004](docs/adr/0004-constructor-validated-immutable-dtos.md)).
- **`Value` results.** API operations return `serde_json::Value` where PHP returns an array; `currency_rates` returns a `CurrencyRates` whose rates are `serde_json::Value` floats. HTML-returning methods return `String`.
- **Typed lists, no runtime type checks.** `set_products` takes `Vec<Product>` and `settle` takes `Option<&[Product]>`, so PHP's `All items must be instances of Product` cannot occur ([ADR 0011](docs/adr/0011-rust-type-system-replaces-runtime-type-checks.md)).
- **Errors are one enum**, not an exception hierarchy (see [Errors](#errors)); PHP's `getPrevious()` is `std::error::Error::source()` on `Error::WayForPay`, which holds the `Error::InvalidArgument` that `currency_rates` passes on for a malformed response. `Error` is `#[non_exhaustive]`, so a `match` on it needs a catch-all arm.
- **A response body that is not a JSON array or string** is `Error::UnexpectedResponse`, the counterpart of the `TypeError` PHP throws ([ADR 0015](docs/adr/0015-non-json-api-response.md)).
- **Listener errors.** A `WayForPayCallbackReceived` listener that returns a WayForPay error gets the same 400 or 403 response as an error the package raises; any other listener error goes to the application's error handler ([ADR 0012](docs/adr/0012-queueable-callback-event.md)).

**Setup and configuration**

- **No `vendor:publish`.** There is no config file to publish. `laravel wayforpay:install` appends the environment variables to `.env.example` ([ADR 0013](docs/adr/0013-install-command-instead-of-vendor-publish.md)).
- **Environment edge cases.** An empty `WAYFORPAY_TIMEOUT` or `WAYFORPAY_HOLD_TIMEOUT` counts as unset. A value that is not a whole number (`abc`, `5.5`, `12abc`, ` 7 `) makes the application refuse to start with "the environment is invalid", where PHP casts it with `(int)` (`abc` becomes 0, `5.5` becomes 5). A whole number outside 60..1728000 still fails at call time with `Error::InvalidArgument`. A `WAYFORPAY_DEBUG` that is not a boolean (`maybe`) also stops the application from starting.

**Client IP**

- `charge()` and the other charge methods send the client's IP only through the `http::middleware::CaptureClientIp` middleware, which the provider appends to the `web` and `api` groups. Handlers outside those groups, commands, jobs and workflows get `127.0.0.1`, the same value PHP's `request()->ip()` gives in the console ([ADR 0014](docs/adr/0014-client-ip-via-request-context.md)).

**Webhooks**

- **Raw bodies, no `TrimStrings`.** The built-in handler decodes every body (JSON, form-urlencoded, multipart, other) from its raw bytes, so input middleware such as `TrimStrings` and `ConvertEmptyStringsToNull` never change the payload. Padded and empty strings reach the signature check and the event as sent. That matches the PHP fixtures, which were recorded with those middleware disabled; in a PHP application that keeps `TrimStrings` enabled the values may be trimmed before the signature check (not verified here).
- **`parse_str` and field limit.** Form and multipart bodies are parsed with a port of PHP's `parse_str` rules and keep only the first `server.max_input_vars` fields (`SERVER_MAX_INPUT_VARS`, default 1000, like PHP's `max_input_vars`). In `a[-5]=x&a[]=y` PHP 8.3 and later gives the second value index `-4`; the port gives `0`.
- **The multipart parser approximates PHP's `rfc1867`.** It accepts CRLF line endings only, looks for `boundary` case-sensitively, refuses boundaries longer than 70 bytes (PHP accepts them) and cuts a field name at a `;` even inside quotes.
- **Empty secret key.** With an empty or whitespace-only `WAYFORPAY_SECRET_KEY` every webhook gets 403 `Invalid signature` and no event is dispatched, whereas PHP accepts a signature computed with the empty key. Outgoing requests are signed as before.
- **JSON depth.** `json_decode`'s default depth of 512 is reproduced: a value may sit inside at most 511 arrays and objects, and deeper bodies are treated as invalid JSON, as in PHP.
- **Queued listeners.** *Unverified:* a queued listener may fail to decode event data nested deeper than about 128 levels, the default recursion limit of the `serde_json` the framework uses. Inline listeners see the full 511 levels.
- **Array-valued fields.** An array in a signed field other than `merchantSignature` answers 500 ("Array to string conversion"), as in PHP; an array `merchantSignature` counts as missing and answers 400.

**Parity fixtures**

- The fixtures in `tests/fixtures` were recorded once from the PHP package 3.2.0 (on PHP 8.5) and are frozen: they are not regenerated and never edited by hand.

## Parity with PHP

Behaviour is checked against fixtures recorded from the PHP package 3.2.0 itself and kept frozen in `tests/fixtures`. The port also carries the PHP test suite, one Rust test per PHP test (PHP's `settle` non-`Product` test is the one without a counterpart, see ADR 0011).

## Architecture decisions

The decisions behind the design are in [`docs/adr`](docs/adr/README.md): ADRs 0001 to 0010 restate the PHP package's decisions for the Rust code, and ADRs 0011 to 0015 record decisions specific to the port. To move PHP code to this crate, see [UPGRADE.md](UPGRADE.md).

## License

MIT. See [LICENSE.md](LICENSE.md).
