# Upgrade guide: from the PHP package to the Rust crate

This crate is a port of `aratkruglik/wayforpay-laravel` 3.2.0, so it starts from the 3.2.0 API. The PHP package's own upgrade notes for earlier versions (1.x to 3.2) do not apply and are not repeated here. This guide maps the PHP code you have to the Rust code you write. The README documents each method in full, and its [Differences from PHP](README.md#differences-from-php) section lists the behaviour that differs.

## Installation and configuration

| PHP | Rust |
|---|---|
| `composer require aratkruglik/wayforpay-laravel` | `cargo add wayforpay-laravel` |
| package auto-discovery | `providers.add(wayforpay_laravel::WayForPayServiceProvider)` in `Application::configure().with_providers(..)` in `src/app.rs` |
| `php artisan vendor:publish --tag=wayforpay-config` | `laravel wayforpay:install` (appends the variables to `.env.example`; there is no config file) |
| `config('wayforpay.merchant_account')` | `app.config().section::<WayForPayConfig>().merchant_account` |
| `WAYFORPAY_*` variables in `.env` | the same six variables, with the same defaults |

`WAYFORPAY_TIMEOUT` and `WAYFORPAY_HOLD_TIMEOUT` must be whole numbers or empty; any other value stops the application at startup, where PHP casts it with `(int)`.

## Calling the service

Every facade function is `async` and returns `Result<_, wayforpay_laravel::Error>`, so a call needs `.await` and `?`. Optional PHP arguments become `Option` arguments. References to DTOs are passed as `&`.

| PHP | Rust |
|---|---|
| `WayForPay::purchase($tx, $returnUrl, $serviceUrl)` | `WayForPay::purchase(&tx, Some(return_url), Some(service_url)).await?` |
| `WayForPay::purchase($tx)` | `WayForPay::purchase(&tx, None, None).await?` |
| `WayForPay::getPurchaseFormData($tx, ..)` | `WayForPay::purchase_form_data(&tx, None, None).await?` |
| `WayForPay::hold($tx, ..)` / `getHoldFormData` | `WayForPay::hold(&tx, ..)` / `hold_form_data` |
| `WayForPay::createInvoice($tx, $returnUrl)` | `WayForPay::create_invoice(&tx, Some(return_url), None).await?` |
| `WayForPay::removeInvoice($ref)` | `WayForPay::remove_invoice(ref).await?` |
| `WayForPay::charge($tx, $card)` | `WayForPay::charge(&tx, &card, None).await?` |
| `WayForPay::holdCharge($tx, $card)` | `WayForPay::hold_charge(&tx, &card, None).await?` |
| `WayForPay::chargeWithToken($tx, $token)` | `WayForPay::charge_with_token(&tx, &token, None).await?` |
| `WayForPay::holdChargeWithToken($tx, $token)` | `WayForPay::hold_charge_with_token(&tx, &token, None).await?` |
| `WayForPay::checkStatus($ref)` | `WayForPay::check_status(ref).await?` |
| `WayForPay::getCurrencyRates($date, 'usd')` | `WayForPay::currency_rates(date, Some("usd")).await?` |
| `WayForPay::refund($ref, 50.0, 'UAH', 'comment')` | `WayForPay::refund(ref, 50.0, "UAH", "comment").await?` |
| `WayForPay::cancelHold($ref, $amount, 'UAH')` | `WayForPay::cancel_hold(ref, amount, "UAH", None).await?` |
| `WayForPay::settle($ref, $amount, 'UAH', $products)` | `WayForPay::settle(ref, amount, "UAH", Some(&products)).await?` |
| `WayForPay::p2pCredit($ref, $amount, 'UAH', $card, $rec2Token)` | `WayForPay::p2p_credit(ref, amount, "UAH", card, rec2_token).await?`, `rec2_token` is `Option<&str>` |
| `WayForPay::p2pAccount($transfer)` | `WayForPay::p2p_account(&transfer).await?` |
| `WayForPay::verify($ref, $returnUrl, $serviceUrl)` | `WayForPay::verify(ref, return_url, Some(service_url), None).await?`; the last argument is the currency, `None` means `UAH` |
| `WayForPay::getVerifyFormData(..)` | `WayForPay::verify_form_data(..)`, same arguments |
| `WayForPay::verifyCard(..)` | `WayForPay::verify_card(..)`, deprecated, always `Error::Logic` |
| `WayForPay::suspendRecurring` / `resumeRecurring` / `removeRecurring` | `suspend_recurring` / `resume_recurring` / `remove_recurring` |
| `WayForPay::handleWebhook($array)` | `WayForPay::handle_webhook(value).await?` |
| `WayForPay::handleWebhookRequest($request)` | `WayForPay::handle_webhook_request(&request).await?` |
| `Mms::addPartner($partner)` | `Mms::add_partner(&partner).await?` |
| `Mms::partnerInfo($code)` | `Mms::partner_info(code).await?` |
| `Mms::updatePartner($code, [..])` | `Mms::update_partner(code, &map).await?`, `map` is a `serde_json::Map<String, Value>` |
| `Mms::addMerchant($merchant)` | `Mms::add_merchant(&merchant).await?` |
| `Mms::merchantInfo($account, $secret)` | `Mms::merchant_info(account, secret).await?` |
| `Mms::merchantBalance($toDate)` | `Mms::merchant_balance(to_date).await?`, `to_date` is `Option<&str>` |

`WayForPayMms` is an alias of `Mms`, as in PHP. Constructor injection of `WayForPayInterface` or `MmsServiceInterface` becomes `laravel::resolve::<dyn WayForPayApi>().await` (or `app.resolve` in a test); the concrete `WayForPayService` and `MmsService` resolve to the same singletons. The traits are `async_trait` traits: an implementation of `WayForPayApi` has to provide every method.

## Names that differ from PHP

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
| exception classes | `Error` variants | See [Exceptions](#exceptions) |

## Building objects

PHP named arguments become fields of an `*Init` struct, with `..Default::default()` for the rest. Constructors validate as before and return `Result<_, Error>`.

```php
$transaction = new Transaction(
    orderReference: 'ORDER_1',
    amount: 100.50,
    currency: 'UAH',
    orderDate: time(),
    client: $client,
    holdTimeout: 7 * 86400,
);
$transaction->addProduct(new Product('T-Shirt', 100.50, 1));
```

```rust
let mut transaction = Transaction::new(TransactionInit {
    order_reference: "ORDER_1".into(),
    amount: 100.50,
    currency: "UAH".into(),
    order_date: 1415379863,
    client: Some(client),
    hold_timeout: Some(7 * 86400),
    ..Default::default()
})?;
transaction.add_product(Product::new("T-Shirt", 100.50, 1)?);
```

| PHP | Rust |
|---|---|
| `new Transaction(..)` | `Transaction::new(TransactionInit { .. })?` |
| `new Client(..)` | `Client::new(ClientInit { .. })?` |
| `new Product($name, $price, $count)` | `Product::new(name, price, count)?` |
| `new Card($number, $month, $year, $cvv, $holder)` | `Card::new(number, month, year, cvv, holder: Option<String>)?` |
| `new CardToken($rec)` | `CardToken::new(rec)?` |
| `new AccountTransfer(..)` | `AccountTransfer::new(AccountTransferInit { .. })?` |
| `new Partner(..)` / `new Merchant(..)` | `Partner::new(PartnerInit { .. })?` / `Merchant::new(MerchantInit { .. })?` |
| `new CompensationCard(..)` | `CompensationCard::new(CompensationCardInit { .. })?` |
| `new CompensationAccount($iban, $okpo, $name, $mfo)` | `CompensationAccount::new(iban, okpo, name, mfo: Option<String>)?` |
| `$transaction->setProducts([..])` | `transaction.set_products(vec![..])` |
| `$transaction->getProducts()` | `transaction.products()?` |
| `$transaction->orderReference` (public property) | `transaction.order_reference()` (fields are private; each has a getter) |

`settle` with an element that is not a `Product` and `setProducts` with such an element are impossible in Rust ([ADR 0011](docs/adr/0011-rust-type-system-replaces-runtime-type-checks.md)).

## Reading results

| PHP | Rust |
|---|---|
| `$response['reasonCode']` | `response["reasonCode"]` (a `serde_json::Value`; `as_i64()`, `as_str()` and so on) |
| `ReasonCode::tryFrom((int) $code)` | `ReasonCode::try_from_i64(code)` |
| `$code->isSuccess()` / `isPending()` | `code.is_success()` / `code.is_pending()` |
| `TransactionStatus::tryFrom($status)` | `TransactionStatus::try_from_str(status)` |
| `$status->isHold()` / `isFinal()` / `isSuccess()` | `status.is_hold()` / `is_final()` / `is_success()` |
| `PartnerStatus::tryFrom` / `CompensationType::tryFrom` | `PartnerStatus::try_from_str` / `CompensationType::try_from_str` |
| `$rates->ratesDate` / `$rates->rates` | `rates.rates_date()` / `rates.rates()` (`rates()` is a map of `serde_json::Value` floats) |

## Exceptions

```php
try {
    WayForPay::refund($ref, 50.0, 'UAH', 'comment');
} catch (WayForPayException $e) {
    $e->getMessage(); $e->getReasonCode(); $e->getResponseData();
}
```

```rust
match WayForPay::refund(reference, 50.0, "UAH", "comment").await {
    Ok(response) => { /* .. */ }
    Err(error) if error.is_wayforpay_error() => {
        let message = error.to_string();
        let reason = error.reason_code();
        let data = error.response_data();
    }
    Err(error) => return Err(error.into()),
}
```

| PHP | Rust |
|---|---|
| `WayForPayException` | `Error::WayForPay { message, reason_code, response_data }` |
| `SignatureMismatchException` (a `WayForPayException`) | `Error::SignatureMismatch(message)`; `is_wayforpay_error()` is true for both |
| `InvalidArgumentException` | `Error::InvalidArgument(message)` |
| `LogicException` | `Error::Logic(message)` |
| `TypeError` from a non-JSON response | `Error::UnexpectedResponse(message)` |
| `ErrorException` ("Array to string conversion") | `Error::PhpWarning(message)` |
| `ConnectionException` | `Error::Http(..)` |
| an exception thrown by an event listener | `Error::Dispatch(..)`, or the WayForPay error itself when the listener returns one |

`getPrevious()` is `std::error::Error::source()`, which `Error::WayForPay` fills where PHP passes a previous exception (a malformed currency rates response):

```rust
let cause = std::error::Error::source(&error).and_then(|source| source.downcast_ref::<Error>());
```

## Webhooks and events

| PHP | Rust |
|---|---|
| `Route::post('wayforpay/callback', WebhookController::class)` in `routes/api.php` | `routing.api(\|route\| { route.post("/wayforpay/callback", wayforpay_laravel::http::handlers::webhook::handle); })` in `with_routing` |
| `Event::listen(WayForPayCallbackReceived::class, fn ($event) => ..)` | `#[listener] async fn on_payment(event: Event<WayForPayCallbackReceived>)` |
| `class X implements ShouldQueue` listener | `#[listener(queued)]` |
| `$event->data['transactionStatus']` | `event.data["transactionStatus"]` |
| `Event::fake()` and `Event::assertDispatched(..)` | `let events = laravel::event::fake();` and `events.assert_dispatched_where::<WayForPayCallbackReceived>(\|event\| ..)` |

The handler keeps its PHP answers: 200 with `{orderReference, status: "accept", time, signature}`, 403 for a bad signature, 400 for other WayForPay errors.

## Testing

| PHP | Rust |
|---|---|
| `Http::fake(['api.wayforpay.com/*' => Http::response([..])])` | `client::fake().with("api.wayforpay.com/api", client::response().json(json!({..}))).prevent_stray_requests()` |
| `Http::assertSent(fn ($request) => ..)` | `http.assert_sent(\|request\| ..)`, reading the body with `serde_json::from_slice(request.body())` |
| `Config::set('wayforpay.secret_key', ..)` in `beforeEach` | `Application::configure().for_testing(..).with_providers(..).with_envs([("WAYFORPAY_SECRET_KEY", ..)])` |
| a facade call in a test | `app.scope(async \|\| WayForPay::refund(..).await).await` |

A complete example is in the README's [Testing](README.md#testing) section.

## Behaviour that differs

The README's [Differences from PHP](README.md#differences-from-php) section covers these in detail: the client IP is recorded by a middleware on the `web` and `api` groups only; form and multipart webhook bodies are read from their raw bytes and capped at `server.max_input_vars` fields; webhook JSON deeper than 511 levels is invalid; a response body that is not a JSON array or string is `Error::UnexpectedResponse`; with an empty or whitespace-only secret key every webhook is rejected with 403 (PHP accepts a signature computed with the empty key), so test suites that sign webhooks with an empty secret now get 403.
