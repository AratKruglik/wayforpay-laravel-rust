# wayforpay-laravel for Laravel Rust Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust crate `wayforpay-laravel` for Laravel Rust with exactly the same functionality as the PHP package `aratkruglik/wayforpay-laravel` 3.2.0: the same requests to WayForPay, the same signatures, the same webhook responses and the same error messages.

**Architecture:** A library crate that plugs into an application through `WayForPayServiceProvider`. `WayForPayService` and `MmsService` are container singletons, reachable through `Inject<T>`, through the trait contracts `WayForPayInterface` / `MmsServiceInterface`, and through facade types `WayForPay::…`, `Mms::…`, `WayForPayMms::…`. Every method that returns `array` in PHP returns `serde_json::Value` with the same keys in the same order. Parity with PHP is proven by fixtures that the PHP package itself generates.

**Tech Stack:** Rust 2024, `laravel-rust` 0.2 (Axum/Tokio), `serde_json` with `preserve_order`, `hmac` + `md-5`, `async-trait`, `thiserror`, `regex`; for fixtures PHP 8.2+, Composer, Pest, Orchestra Testbench.

**Spec:** The PHP package source at tag `3.2.0` (commit `457bcdf`, https://github.com/AratKruglik/wayforpay-laravel/tree/3.2.0) is the specification. Every task names the PHP file it ports. Framework reference: Laravel Rust docs via Context7 library id `/laravel/rust-framework`.

## Global Constraints

- Reference behaviour: PHP package `aratkruglik/wayforpay-laravel` tag `3.2.0`. Any behavioural difference from it is a bug.
- Crate name `wayforpay-laravel`, lib name `wayforpay_laravel`, version `0.1.0`, license MIT, edition 2024. The crates.io name was free on 2026-12-05.
- Dependencies: `laravel-rust = { version = "0.2", default-features = false }`; `serde = { version = "1", features = ["derive"] }`; `serde_json = { version = "1", features = ["preserve_order"] }`; `hmac = "0.13"`; `md-5 = "0.11"`; `async-trait = "0.1"`; `thiserror = "2"`; `regex = "1"`. Dev: `tokio = { version = "1", features = ["macros", "rt-multi-thread"] }`.
- No HTTP client other than `laravel::http::client`: `client::fake()` intercepts only that client.
- MSRV equals the `rust-version` declared by `laravel-rust` 0.2.0 (read it in Task 1 and copy it into `Cargo.toml`).
- Methods that return `array` in PHP return `Result<serde_json::Value, Error>`; keys and key order match the PHP array. Methods that return `string` return `Result<String, Error>`. `getCurrencyRates` returns `Result<CurrencyRates, Error>` as in PHP.
- Method names: PHP camelCase becomes snake_case (`getPurchaseFormData` → `get_purchase_form_data`). No other renames.
- Error messages are copied verbatim from PHP, including quotes and punctuation.
- Constants copied from PHP unchanged: `https://api.wayforpay.com/api`, `https://api.wayforpay.com/regularApi`, `https://api.wayforpay.com/mms/`, `https://secure.wayforpay.com/pay`, `https://secure.wayforpay.com/verify`, `PURCHASE_TIMEOUT = 49000`, `INVOICE_TIMEOUT = 86400`, `HOLD_TIMEOUT_MIN = 60`, `HOLD_TIMEOUT_MAX = 1728000`, currencies `UAH, USD, EUR, PLN, GBP`, `orderReference` at most 64 bytes.
- String lengths are counted in bytes like PHP `strlen`: use `str::len()`, never `chars().count()`.
- Numbers inside a signature string are formatted like PHP `(string)` (floats with `precision=14`, ints as decimal). Numbers inside a JSON body are serialized like PHP `json_encode` (`serialize_precision=-1`): `100.0` for a float, `100` for an int. All of this lives in one module, `src/php.rs`.
- `FILTER_VALIDATE_URL` and `FILTER_VALIDATE_EMAIL` are ported from php-src (`ext/filter/logical_filters.c` and `main/php_url.c`, PHP 8.2 branch), not replaced by the `url` crate or a home-made regex.
- `Debug` for `WayForPayConfig`, `Card`, `CardToken`, `AccountTransfer`, `CompensationCard`, `CompensationAccount` is hand-written with the same masking as PHP `__debugInfo`; `secret_key` prints as `"***"`.
- The config key `debug` exists but PHP 3.2.0 never reads it. Same in Rust: the field exists, no behaviour hangs on it.
- All project documentation (README, ADRs, docs/, comments in examples) is written in English.

## Review Focus

1. **Fractional amounts in signatures.** `100.0`, `99.99`, `0.1 + 0.2`, `1e15`, `1234567.891` must produce the PHP strings `100`, `99.99`, `0.3`, `1.0E+15`, `1234567.891`, or WayForPay rejects the payment with reason 1124. Test in Task 2.
2. **Webhook amounts of different JSON types.** `amount` arrives as JSON int, float or string, `reasonCode` as int or string; the signature check behaves like PHP for each. Test in Task 13.
3. **Cyrillic in product names and client names.** Limits 255/100 are bytes (128 Cyrillic letters = 256 bytes = error); JSON bodies carry `т`-style escapes like `json_encode` without flags; the HTML form escapes like `htmlspecialchars(ENT_QUOTES)`. Tests in Tasks 2, 4 and 8.
4. **Unusual webhook bodies.** Empty body, form-urlencoded body with JSON as the key, `multipart/form-data`, invalid JSON: response 400 `{"status":"error","message":"Missing required webhook field: merchantAccount"}` as in PHP. Test in Task 13.
5. **`charge` outside an HTTP request.** In a queue job, command or workflow there is no current request; when the transaction has a `client`, `clientIpAddress` must be `127.0.0.1`, as in the PHP console. Test in Task 9.

---

## File Structure

| Rust file | Responsibility | PHP reference |
| --- | --- | --- |
| `Cargo.toml`, `src/lib.rs` | Manifest, module tree, re-exports | `composer.json` |
| `src/php.rs` | PHP compatibility: `to_php_string`, `php_float_to_string`, `implode`, `json_encode`, `htmlspecialchars`, `filter_validate_url`, `filter_validate_email` | PHP built-ins |
| `src/error.rs` | `Error` | `Exceptions/*.php`, `InvalidArgumentException`, `LogicException` |
| `src/enums/{mod,reason_code,transaction_status,partner_status,compensation_type}.rs` | Enums | `Enums/*.php` |
| `src/domain/validate.rs` | Shared validators | `Domain/Concerns/*.php` |
| `src/domain/{transaction,product,client,card,card_token,account_transfer,currency_rates}.rs` | Payment DTOs | `Domain/*.php` |
| `src/domain/{partner,merchant,compensation_card,compensation_account}.rs` | MMS DTOs | `Domain/*.php` |
| `src/signature.rs` | `SignatureGenerator` | `Services/SignatureGenerator.php` |
| `src/config.rs` | `WayForPayConfig` section | `Config/wayforpay.php` |
| `src/provider.rs` | `WayForPayServiceProvider` | `WayForPayServiceProvider.php` |
| `src/contracts.rs` | `WayForPayInterface`, `MmsServiceInterface` | `Contracts/*.php` |
| `src/http.rs` | `post_json`, `parse_response` | `Services/Concerns/HandlesApiResponse.php` |
| `src/service/mod.rs` | `WayForPayService`, `send_request`, `prepare_transaction_data`, `validate_url` | `Services/WayForPayService.php` |
| `src/service/{forms,invoice,charge,operations,regular,currency_rates,webhook}.rs` | Service methods by group | `Services/WayForPayService.php` |
| `src/client_ip.rs` | Middleware that stores the request IP in the request context | `request()->ip()` |
| `src/mms.rs` | `MmsService` | `Services/MmsService.php` |
| `src/events.rs` | `WayForPayCallbackReceived` | `Events/WayForPayCallbackReceived.php` |
| `src/webhook_controller.rs` | `pub async fn webhook_controller` | `Http/Controllers/WebhookController.php` |
| `src/facades.rs` | `WayForPay`, `Mms`, `WayForPayMms` | `Facades/*.php` |
| `src/commands.rs` | `wayforpay:install` | `publishes(...)` in the provider |
| `tools/parity/` | Composer project that runs PHP 3.2.0 and writes fixtures | — |
| `tests/fixtures/*.json` | Generated fixtures (committed) | — |
| `tests/common/mod.rs` | `create()` test app, `fixture(name)` loader | `tests/TestCase.php`, `tests/Pest.php` |
| `tests/<php_test_name>.rs` | One Rust test file per PHP test file | `tests/Unit/*`, `tests/Feature/*` |
| `docs/adr/*.md` | ADRs 0001–0010 carried over, plus 0011–0013 for Rust-specific decisions | `docs/adr/*` |

`tests/common/mod.rs` builds the test application with `Application::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_providers(|p| { p.add(WayForPayServiceProvider); })` and sets the env values that PHP tests set with `Config::set` in `beforeEach`: `WAYFORPAY_MERCHANT_ACCOUNT=test_merch_n1`, `WAYFORPAY_MERCHANT_DOMAIN=www.market.ua`, `WAYFORPAY_SECRET_KEY=flk3409refn54t54t*FNJRET`. Per-test overrides use `with_env`.

### Test porting rule (applies to every task)

Each PHP test file maps to one Rust test file named after it in snake_case (`tests/Feature/HoldTest.php` → `tests/hold_test.rs`). Each `it('...')` / `test('...')` becomes one `#[laravel::test(app = common::create)]` (or plain `#[test]` for pure code) named after the description in snake_case, with the same inputs and the same assertions. `Http::fake([...])` becomes `client::fake().with(...).prevent_stray_requests()`; `Http::assertSent(fn)` becomes `http.assert_sent(|request| ...)`; `Event::fake()` becomes `event::fake()`; `expect(fn)->toThrow(X::class, 'msg')` becomes `assert!(matches!(err, Error::X ..))` plus `assert_eq!(err.to_string(), "msg")`. The PHP suite has 276 tests; the Rust suite must have at least 276 ported tests plus the parity tests below.

---

### Task 1: Crate skeleton and PHP parity harness

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`, `.gitignore`, `rustfmt.toml`, `.github/workflows/ci.yml`, `README.md` (stub), `LICENSE.md`
- Create: `tools/parity/composer.json`, `tools/parity/phpunit.xml`, `tools/parity/tests/Pest.php`, `tools/parity/tests/GenerateFixturesTest.php`, `tools/parity/README.md`
- Create: `tests/fixtures/.gitkeep`, `tests/common/mod.rs`, `tests/smoke.rs`

**Interfaces:**
- Produces: fixture files with the shapes below, consumed by Tasks 2, 4, 5, 8–13.
  - `tests/fixtures/php_strings.json`: `[{"input": <json number|string|bool|null>, "php_string": "...", "json_encode": "..."}]`
  - `tests/fixtures/filters.json`: `{"url": [{"input": "...", "valid": bool}], "email": [{"input": "...", "valid": bool}]}`
  - `tests/fixtures/html.json`: `[{"input": "...", "escaped": "..."}]`
  - `tests/fixtures/signatures.json`: `[{"method": "generateForPurchase", "data": {...}, "expected": "<hex>"}]`
  - `tests/fixtures/requests/<scenario>.json`: `{"call": "<method>", "args": {...}, "config": {...}, "fake_response": {...}, "sent": [{"url": "...", "body": "<raw JSON string exactly as sent>"}], "result": <json>|null, "error": {"class": "...", "message": "..."}|null}`
  - `tests/fixtures/forms/<scenario>.json`: `{"call": "...", "args": {...}, "html": "...", "form_data": {...}}`
  - `tests/fixtures/webhook/<scenario>.json`: `{"content_type": "...", "raw_body": "...", "status": 200|400|403, "response_without_time": {...}, "dispatched": bool}`
- Produces: `tests/common/mod.rs` → `pub fn create() -> Application`, `pub fn fixture(path: &str) -> serde_json::Value`.

- [ ] **Step 1: Read the framework's MSRV.** Run `cargo info laravel-rust@0.2.0` and copy `rust-version` into `Cargo.toml`.
- [ ] **Step 2: Write `Cargo.toml` and an empty `src/lib.rs`** with the dependencies from Global Constraints. Run `cargo build`. Expected: success.
- [ ] **Step 3: Write the parity Composer project.** `tools/parity/composer.json` requires `"aratkruglik/wayforpay-laravel": "3.2.0"`, `orchestra/testbench`, `pestphp/pest`. `GenerateFixturesTest.php` boots Testbench with the provider and the three config values above, wraps `Http::fake()` with a sequence per scenario, calls each scenario and writes the JSON files listed in Interfaces into `../../tests/fixtures/`. The raw body is taken from `Http::recorded()` → `$request->body()`. Scenarios: every public method of `WayForPayService` and `MmsService` at least once with minimal args and once with every optional field set; one error scenario per distinct exception message in `WayForPayService.php`, `MmsService.php`, `HandlesApiResponse.php`; all webhook branches of `decodeWebhookPayload`. Float inputs for `php_strings.json`: `0, 1, 100.0, 100.5, 99.99, 0.1+0.2, 1e15, 1e-7, 1234567.891, 0.30000000000000004, -1.5, 1e21`; also ints, numeric strings, `true`, `false`, `null`.
- [ ] **Step 4: Generate fixtures.** Run `cd tools/parity && composer install && vendor/bin/pest`. Expected: PASS and the fixture files exist. Commit them.
- [ ] **Step 5: Write `tests/common/mod.rs` and `tests/smoke.rs`** with `#[laravel::test(app = common::create)] async fn application_boots_with_provider(app: Application)` asserting `app.config().section::<WayForPayConfig>()` is reachable (enable this assertion after Task 6; until then assert the app boots).
- [ ] **Step 6: CI.** `ci.yml` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and a job that regenerates fixtures with PHP 8.2 and fails on `git diff --exit-code tests/fixtures`.
- [ ] **Step 7: Commit** `chore: crate skeleton and PHP parity fixtures`.

### Task 2: PHP compatibility layer

**Files:**
- Create: `src/php.rs`
- Test: `tests/php_compat_test.rs`

**Interfaces:**
- Produces:
  - `pub fn to_php_string(value: &serde_json::Value) -> String` — PHP `(string)` cast: int → decimal, float → `php_float_to_string`, string → itself, `true` → `"1"`, `false`/`null` → `""`, array → `"Array"`.
  - `pub fn php_float_to_string(value: f64) -> String` — PHP `(string)$float` with `precision=14` (`%.14G`, trailing zeros trimmed, exponent form `1.0E+15`, `1.0E-7`; `-0` → `"-0"`; `INF` → `"INF"`, `NAN` → `"NAN"`).
  - `pub fn implode(sep: &str, values: &[serde_json::Value]) -> String`
  - `pub fn json_encode(value: &serde_json::Value) -> String` — like PHP `json_encode` without flags: escapes `/` as `\/` and every non-ASCII char as `\uXXXX` (UTF-16 surrogate pairs above U+FFFF); floats with integral value print with `.0`.
  - `pub fn htmlspecialchars(s: &str) -> String` — `ENT_QUOTES | ENT_SUBSTITUTE | ENT_HTML401`, UTF-8: `&`→`&amp;`, `"`→`&quot;`, `'`→`&#039;`, `<`→`&lt;`, `>`→`&gt;`.
  - `pub fn filter_validate_url(s: &str) -> bool`
  - `pub fn filter_validate_email(s: &str) -> bool`
  - `pub fn parse_url_scheme(s: &str) -> Option<String>` — the `scheme` part of PHP `parse_url`.

- [ ] **Step 1: Write failing tests.** `php_strings_match_php` iterates `fixture("php_strings.json")` and asserts `to_php_string(&input) == php_string` and `json_encode(&input) == json_encode` for each row. `filters_match_php` iterates `fixture("filters.json")` for both filters. `htmlspecialchars_matches_php` iterates `fixture("html.json")`. Plus explicit cases: `php_float_to_string(100.0) == "100"`, `php_float_to_string(0.1 + 0.2) == "0.3"`, `php_float_to_string(1e15) == "1.0E+15"`, `json_encode(&json!({"name": "Тест/1"})) == r#"{"name":"Тест\/1"}"#`.
- [ ] **Step 2: Run** `cargo test --test php_compat_test`. Expected: FAIL (functions missing).
- [ ] **Step 3: Implement `src/php.rs`.** `php_float_to_string`: format with `{:.13e}` to get 14 significant digits, then choose fixed or exponent form as php-src `zend_gcvt` does with `precision=14` (exponent form when the decimal exponent is `< -4` or `>= 15`; confirm the bound against the `1e15` and `1e-7` fixture rows), trim trailing zeros, add `.0` to an integral mantissa in exponent form. `json_encode`: write a custom serializer over `serde_json::Value` (do not rely on `serde_json::to_string`, which keeps non-ASCII and `/`). `filter_validate_*`: port from php-src 8.2 `logical_filters.c` (`php_filter_validate_url`, `php_filter_validate_email` with its regex) and `php_url_parse_ex2` for the URL parts it needs.
- [ ] **Step 4: Run** `cargo test --test php_compat_test`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: PHP compatibility helpers`.

### Task 3: Errors and enums

**Files:**
- Create: `src/error.rs`, `src/enums/mod.rs`, `src/enums/reason_code.rs`, `src/enums/transaction_status.rs`, `src/enums/partner_status.rs`, `src/enums/compensation_type.rs`
- Test: `tests/reason_code_test.rs`, `tests/transaction_status_test.rs`, `tests/mms_enum_test.rs`, `tests/exception_test.rs` (unit part)

**Interfaces:**
- Produces:

```rust
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")] InvalidArgument(String),          // PHP InvalidArgumentException
    #[error("{0}")] Logic(String),                    // PHP LogicException
    #[error("{message}")] WayForPay { message: String, reason_code: Option<ReasonCode>, response_data: serde_json::Value }, // WayForPayException
    #[error("{0}")] SignatureMismatch(String),        // SignatureMismatchException (subclass of WayForPayException)
    #[error(transparent)] Http(#[from] laravel::http::client::Error), // Illuminate ConnectionException etc.
}
impl Error {
    pub fn is_wayforpay_exception(&self) -> bool;     // true for WayForPay and SignatureMismatch
    pub fn reason_code(&self) -> Option<ReasonCode>;  // None for SignatureMismatch, as in PHP
    pub fn response_data(&self) -> serde_json::Value; // json!({}) unless WayForPay; PHP default []
}
impl From<Error> for laravel::Error;
```

  - `ReasonCode`: `#[repr(i64)]` with the 21 cases and values from `Enums/ReasonCode.php`; `pub fn try_from_i64(v: i64) -> Option<Self>` (PHP `tryFrom`), `is_success()`, `is_pending()`, `description() -> &'static str` with the exact strings.
  - `TransactionStatus`: 10 string-backed cases (`Approved` … `accept`); `try_from_str`, `as_str`, `is_final()`, `is_success()`, `is_hold()` as in PHP.
  - `PartnerStatus`, `CompensationType`: same pattern from their PHP files.
- [ ] **Step 1: Port tests** from `tests/Unit/ReasonCodeTest.php`, `TransactionStatusTest.php`, `MmsEnumTest.php`, and the parts of `tests/Feature/ExceptionTest.php` that build exceptions directly. Add `signature_mismatch_default_message` asserting `Error::SignatureMismatch("Signature mismatch".into()).to_string() == "Signature mismatch"`.
- [ ] **Step 2: Run** `cargo test --test reason_code_test --test transaction_status_test --test mms_enum_test --test exception_test`. Expected: FAIL.
- [ ] **Step 3: Implement** the files above.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat: errors and enums`.

### Task 4: Domain DTOs and validators

**Files:**
- Create: `src/domain/mod.rs`, `src/domain/validate.rs`, one file per DTO listed in File Structure
- Test: `tests/domain_test.rs`, `tests/mms_domain_test.rs`

**Interfaces:**
- Consumes: `php::filter_validate_url`, `php::filter_validate_email`, `Error::InvalidArgument`.
- Produces (fields are private, getters named like the PHP properties in snake_case; every constructor returns `Result<Self, Error>` and runs PHP's `validate()` in the same order so the first error message matches):
  - `Product::new(name: impl Into<String>, price: f64, count: i64)`; `to_array() -> Value` with keys `name, price, count`.
  - `Client::new(ClientInit)` where `ClientInit { name_first, name_last, email, phone, address, city, country: Option<String> }` (`Default`); `to_array()` with keys `clientFirstName … clientCountry`, nulls removed.
  - `Transaction::new(TransactionInit)` where `TransactionInit { order_reference: String, amount: f64, currency: String, order_date: i64, client: Option<Client>, payment_systems, default_payment_system: Option<String>, order_timeout, order_lifetime: Option<i64>, regular_mode, regular_on, date_next, date_end: Option<String>, regular_count: Option<i64>, regular_amount: Option<f64>, hold_timeout: Option<i64> }`; `add_product(&mut self, Product) -> &mut Self`; `set_products(&mut self, Vec<Product>) -> &mut Self`; `get_products(&self) -> Result<&[Product], Error>` (error `Transaction must have at least one product`); consts `HOLD_TIMEOUT_MIN = 60`, `HOLD_TIMEOUT_MAX = 1728000`. PHP `setProducts` type-checks elements; in Rust the type system does it, so that error path does not exist (document in ADR 0011).
  - `Card::new(card_number, exp_month, exp_year, cvv, holder_name: Option<String>)`; `Card::is_valid_luhn(&str) -> bool`; `to_array()` keys `card, expMonth, expYear, cardCvv, cardHolder`; `Debug` masks like `__debugInfo`.
  - `CardToken::new(rec_token)`; `rec_token()`; `to_array()` → `{"recToken": ...}`; `Debug` masks (first 6 + `*` + last 4; `*` only when length ≤ 10).
  - `AccountTransfer::new(AccountTransferInit)`; `to_array()`; `Debug` via `CompensationAccount::mask_iban` / `mask_okpo`.
  - `CurrencyRates::new(rates_date: i64, rates: IndexMap-like Vec<(String, f64)>)` — use `serde_json::Map<String, Value>` to keep order; getters `rates_date()`, `rates()`, plus every public method of `Domain/CurrencyRates.php`.
  - `Partner`, `Merchant`, `CompensationCard`, `CompensationAccount` with the constructors, `to_array()` and static helpers (`validate_iban`, `validate_okpo`, `mask_iban`, `mask_okpo`) from their PHP files.
  - `validate.rs`: `assert_valid_order_reference`, `assert_valid_currency`, `assert_valid_email`, `assert_valid_phone`, `assert_valid_url`, `assert_valid_card_number`, `assert_valid_exp_month`, `assert_valid_exp_year`, `assert_valid_cvv`, `assert_valid_holder_name`, with PHP's regexes verbatim (`/^(0[1-9]|1[0-2])$/`, `/^\d{2}$/`, `/^\d{3,4}$/`, `/^\+?[\d\s\-()]{6,20}$/`, `/^[A-Z]{2,3}$/`, `/^[A-Za-z0-9._:\-]+$/D`). PHP `$` without `/D` also matches before a trailing `\n`; replicate with `(?:\n)?\z` where PHP lacks `/D`.
- [ ] **Step 1: Port tests** from `tests/Unit/DomainTest.php` and `tests/Unit/MmsDomainTest.php`. Add `product_name_limit_counts_bytes`: a name of 128 × `"ї"` (256 bytes) fails with `Product name is too long (max 255 characters)`; 127 × `"ї"` passes. Add `month_regex_rejects_trailing_newline_like_php` / `accepts` according to what PHP does for `"01\n"` (record the PHP result in `filters.json` in Task 1 if needed).
- [ ] **Step 2: Run** `cargo test --test domain_test --test mms_domain_test`. Expected: FAIL.
- [ ] **Step 3: Implement** the DTOs and validators.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat: domain DTOs with PHP-identical validation`.

### Task 5: Signature generator

**Files:**
- Create: `src/signature.rs`
- Test: `tests/signature_generator_test.rs`, `tests/signature_verification_test.rs`

**Interfaces:**
- Consumes: `php::to_php_string`, `php::implode`.
- Produces: `pub struct SignatureGenerator { secret_key: String }` (`Debug` hides the key) with
  - `new(secret_key: impl Into<String>)`, `generate(&self, params: &[Value]) -> String` (HMAC-MD5 of `implode(";", params)`, lowercase hex), `verify(&self, params: &[Value], signature: &str) -> bool` (constant-time via `Mac::verify_slice` on the decoded hex; false on bad hex or length).
  - One method per PHP method, taking `&serde_json::Map<String, Value>` and returning `String`: `generate_for_purchase`, `generate_for_refund`, `generate_for_check_status`, `generate_for_currency_rates`, `generate_for_remove_invoice`, `generate_for_p2p_credit`, `generate_for_settle`, `generate_for_verify`, `generate_for_charge`, `generate_for_service_url`, `generate_for_add_partner`, `generate_for_partner_info`, `generate_for_update_partner`, `generate_for_add_merchant`, `generate_for_merchant_balance`, `generate_for_p2p_account`; and `generate_response_signature(&self, order_reference: &str, status: &str, time: i64) -> String`. Field lists and `?? ''` defaults copied from `SignatureGenerator.php`. A missing required key (PHP warning + null → `""`) maps to `""` too.
- [ ] **Step 1: Write tests.** `signatures_match_php_fixtures` iterates `fixture("signatures.json")`, dispatches on `method` and asserts equality with `expected`. Port `SignatureGeneratorTest.php` and `SignatureVerificationTest.php`. Add `purchase_signature_with_float_amount_matches_php` using amount `0.1 + 0.2` from the fixture.
- [ ] **Step 2: Run** `cargo test --test signature_generator_test --test signature_verification_test`. Expected: FAIL.
- [ ] **Step 3: Implement** `src/signature.rs`.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat: HMAC-MD5 signature generator`.

### Task 6: Config, provider, container, contracts

**Files:**
- Create: `src/config.rs`, `src/provider.rs`, `src/contracts.rs`, `src/client_ip.rs`
- Modify: `src/lib.rs`, `tests/smoke.rs`
- Test: `tests/provider_test.rs`

**Interfaces:**
- Produces:

```rust
#[derive(Clone, laravel::config::Section)]
pub struct WayForPayConfig {
    #[env("WAYFORPAY_MERCHANT_ACCOUNT", default = "")] pub merchant_account: String,
    #[env("WAYFORPAY_SECRET_KEY", default = "")]       pub secret_key: String,
    #[env("WAYFORPAY_MERCHANT_DOMAIN", default = "")]  pub merchant_domain: String,
    #[env("WAYFORPAY_TIMEOUT", seconds, default = 30)] pub timeout: laravel::time::ExactDuration,
    #[env("WAYFORPAY_HOLD_TIMEOUT")]                   pub default_hold_timeout: Option<i64>,
    #[env("WAYFORPAY_DEBUG", default = false)]         pub debug: bool,
}
pub struct WayForPayServiceProvider;
// config(): config.discover(env!("CARGO_CRATE_NAME"), env)
// register(): singletons SignatureGenerator, WayForPayService, MmsService;
//             contracts via singleton_as: Arc<dyn WayForPayInterface>, Arc<dyn MmsServiceInterface>;
//             app.middleware().web(|w| w.append(CaptureClientIp)); same for api;
//             app.commands(): discover (Task 14).
#[async_trait] pub trait WayForPayInterface: Send + Sync { /* every method of Contracts/WayForPayInterface.php, async where it does HTTP, snake_case */ }
#[async_trait] pub trait MmsServiceInterface: Send + Sync { /* every method of Contracts/MmsServiceInterface.php */ }
```

  - `WayForPayInterface::handle_webhook_request` takes `&laravel::http::Request` (PHP `Request`).
  - `client_ip.rs`: `pub struct CaptureClientIp;` middleware that stores `request.ip().to_string()` in the request context under key `"wayforpay.client_ip"`; `pub fn current_client_ip() -> Option<String>` reads it. Before writing it, look up the context API (`laravel::context`) via Context7 `/laravel/rust-framework`; the docs show `laravel::context::get("tenant")`. If the context has no setter, store the IP in a `tokio::task_local!` set by the middleware.
  - Missing config values are allowed (PHP defaults to `''`), so no `required`.
- [ ] **Step 1: Write tests.** `provider_registers_services`: resolve `WayForPayService`, `MmsService`, `SignatureGenerator`, `dyn WayForPayInterface`, `dyn MmsServiceInterface` with `laravel::resolve` inside `app.scope`; `services_are_singletons`: two resolves return the same `Arc` pointer; `config_reads_env`: `with_env("WAYFORPAY_TIMEOUT", "5")` → `timeout == 5.seconds()`; `config_debug_masks_secret`: `format!("{:?}", config)` does not contain the secret. Port `tests/Feature/FacadeTest.php` cases that resolve `'wayforpay'` / `'wayforpay.mms'` from the container as resolves by type.
- [ ] **Step 2: Run** `cargo test --test provider_test`. Expected: FAIL.
- [ ] **Step 3: Implement** the files (service structs may be empty shells with constructors from Task 7).
- [ ] **Step 4: Run** `cargo test --test provider_test --test smoke`. Expected: PASS.
- [ ] **Step 5: Commit** `feat: service provider, config and contracts`.

### Task 7: HTTP transport and response parsing

**Files:**
- Create: `src/http.rs`, `src/service/mod.rs`
- Test: `tests/http_parse_test.rs`

**Interfaces:**
- Consumes: `php::json_encode`, `Error`, `ReasonCode`, `WayForPayConfig`.
- Produces:
  - `pub(crate) async fn post_json(url: &str, body: &Value, timeout: ExactDuration) -> Result<laravel::http::client::Response, Error>` — sends `php::json_encode(body)` as the raw body with content type `application/json` and `Accept: application/json` (Laravel `asJson()` sets both), via `client::post(url).body(json, "application/json").accept_json().timeout(timeout)`.
  - `pub(crate) fn parse_response(response: &Response, error_prefix: &str, return_key: Option<&str>) -> Result<Value, Error>` — port of `HandlesApiResponse::parseResponse`: failed → `Error::WayForPay { message: format!("{error_prefix} request failed"), reason_code: None, response_data: json!({"status": status, "body": body}) }`; `reasonCode` present and known and neither success nor pending → error with `reason` or description; `return_key` missing → `Failed to retrieve {key} from API response`. A non-JSON body: PHP `json()` returns null and the method returns null → return `Value::Null`.
  - `pub struct WayForPayService { signature: Arc<SignatureGenerator>, merchant_account, merchant_domain, secret_key: String, timeout: ExactDuration, default_hold_timeout: Option<i64> }` with `pub fn new(signature: Arc<SignatureGenerator>, config: &WayForPayConfig) -> Self`, `pub(crate) async fn send_request(&self, data: Value) -> Result<Value, Error>` (posts to `https://api.wayforpay.com/api`, `parse_response(.., "API", None)`), `pub(crate) fn validate_url(&self, url: &str, param: &str) -> Result<String, Error>` (`Invalid {param}: must be a valid HTTP/HTTPS URL`), `pub(crate) fn prepare_transaction_data(&self, tx: &Transaction, is_hold: bool) -> Result<Map<String, Value>, Error>` and `resolve_hold_timeout` ported line by line (key order: the nine base keys, then optional keys in PHP order, nulls dropped; `holdTimeout` only when `is_hold`).
- [ ] **Step 1: Write tests** for `parse_response` with `client::fake()` responses: 500 → `API request failed` with status/body; `{"reasonCode":1101,"reason":"Declined"}` → error `Declined` with `ReasonCode::DeclinedByIssuer`; `{"reasonCode":5105}` → Ok (pending); `{"reasonCode":9999}` → Ok (unknown code); `return_key` missing → message `Failed to retrieve url from API response`; HTML body → `Value::Null`. Test `prepare_transaction_data_key_order` against a fixture body from `requests/charge_full.json`.
- [ ] **Step 2: Run** `cargo test --test http_parse_test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: HTTP transport and response parsing`.

### Task 8: Payment, hold and verify forms

**Files:**
- Create: `src/service/forms.rs`
- Test: `tests/way_for_pay_service_test.rs` (form parts), `tests/verify_form_and_webhook_fixes_test.rs` (form parts), `tests/forms_parity_test.rs`

**Interfaces:**
- Consumes: Task 7 helpers, `SignatureGenerator::generate_for_purchase`, `generate_for_verify`, `php::htmlspecialchars`.
- Produces on `WayForPayService`:
  - `purchase(&self, tx: &Transaction, return_url: Option<&str>, service_url: Option<&str>) -> Result<String, Error>`
  - `get_purchase_form_data(&self, tx, return_url, service_url) -> Result<Value, Error>`
  - `hold(..) -> Result<String, Error>`, `get_hold_form_data(..) -> Result<Value, Error>` (adds `merchantTransactionType: "AUTH"` last)
  - `get_verify_form_data(&self, order_reference: &str, return_url: &str, service_url: Option<&str>, currency: &str) -> Result<Value, Error>` — `currency: Option<&str>`, `None` means PHP's default `"UAH"`; the same applies to `verify` and `verify_card`
  - `verify(&self, order_reference, return_url, service_url, currency) -> Result<String, Error>` (form action `https://secure.wayforpay.com/verify`)
  - `#[deprecated] verify_card(&self, order_reference: &str, currency: Option<&str>) -> Result<std::convert::Infallible, Error>` returning `Error::Logic` with the PHP message.
  - `fn generate_auto_submit_form(form_data: &Map<String, Value>, action_url: &str) -> String` reproducing the PHP heredoc byte for byte, including indentation, `\n` after each input, and `name="key[]"` for arrays.
- [ ] **Step 1: Write tests.** `forms_match_php` iterates `fixture("forms/*.json")` and asserts `html` and `form_data` equality (form values compared as JSON, HTML compared as strings). Port form-related cases from `WayForPayServiceTest.php`, `HoldTest.php`, `VerifyFormAndWebhookFixesTest.php`. Add `form_escapes_cyrillic_and_quotes` (product `Чай "O'Neil" <1>`).
- [ ] **Step 2: Run** `cargo test --test forms_parity_test --test way_for_pay_service_test`. Expected: FAIL.
- [ ] **Step 3: Implement** `src/service/forms.rs`.
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: purchase, hold and verify forms`.

### Task 9: Invoices and charges

**Files:**
- Create: `src/service/invoice.rs`, `src/service/charge.rs`
- Test: `tests/invoice_test.rs`, `tests/token_charge_test.rs`, `tests/token_charge_qa_test.rs`, `tests/hold_test.rs` (charge parts), `tests/requests_parity_test.rs`

**Interfaces:**
- Consumes: Tasks 4, 5, 7; `client_ip::current_client_ip()`.
- Produces on `WayForPayService` (all `async`, all `-> Result<Value, Error>`):
  - `create_invoice(tx, return_url: Option<&str>, service_url: Option<&str>)` — `return_url` is accepted and ignored, as in PHP; `serviceUrl` is not URL-validated, as in PHP.
  - `remove_invoice(order_reference: &str)`
  - `charge(tx, card: &Card, service_url)`, `hold_charge(tx, card, service_url)`, `charge_with_token(tx, token: &CardToken, service_url)`, `hold_charge_with_token(tx, token, service_url)`; shared `send_charge(tx, payable: Payable<'_>, is_hold, service_url)` with `enum Payable<'a> { Card(&'a Card), Token(&'a CardToken) }`.
  - Key order of the charge body: prepared data, `transactionType`, `merchantTransactionType`, `merchantTransactionSecureType`, `apiVersion`, payable keys, `merchantSignature`, client keys, `clientIpAddress` (only when `tx.client` is set; value `current_client_ip().unwrap_or("127.0.0.1")`), `serviceUrl`.
- [ ] **Step 1: Write tests.** `requests_match_php` iterates `fixture("requests/*.json")` for these methods: installs `client::fake().with("api.wayforpay.com/*", fake_response).prevent_stray_requests()`, calls the method, asserts `http.recorded()[0].0` body text equals `sent[0].body` exactly and the result/error equals the fixture. Port `InvoiceTest.php`, `TokenChargeTest.php`, `TokenChargeQaTest.php`, charge cases of `HoldTest.php`. Add `charge_outside_request_uses_localhost_ip` (call through `laravel::resolve` in `app.scope`, no HTTP request; body has `"clientIpAddress":"127.0.0.1"`) and `charge_inside_request_uses_request_ip` (test route that calls `charge`, request sent from the test client; body has the test client IP).
- [ ] **Step 2: Run** `cargo test --test invoice_test --test token_charge_test --test token_charge_qa_test --test hold_test --test requests_parity_test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: invoices and card/token charges`.

### Task 10: Status, refunds, settle, P2P and recurring operations

**Files:**
- Create: `src/service/operations.rs`, `src/service/regular.rs`
- Test: `tests/extra_methods_test.rs`, `tests/regular_payment_test.rs`, `tests/p2p_account_test.rs`, `tests/hold_test.rs` (settle/cancel parts); `tests/requests_parity_test.rs` covers these methods too

**Interfaces:**
- Produces on `WayForPayService` (`async`, `-> Result<Value, Error>`):
  - `check_status(order_reference: &str)`
  - `refund(order_reference: &str, amount: f64, currency: &str, comment: &str)`
  - `cancel_hold(order_reference, amount, currency, comment: &str)` — PHP default comment `"Hold cancelled"`; the facade method `WayForPay::cancel_hold` takes `Option<&str>` and fills the default.
  - `p2p_credit(order_reference, amount, currency, card_beneficiary: &str, rec2_token: Option<&str>)` — `rec2Token: null` stays in the JSON body, as in PHP.
  - `settle(order_reference, amount, currency, products: Option<&[Product]>)` — product arrays appended after the signature in the order `productName, productPrice, productCount` (differs from purchase, keep it).
  - `suspend_recurring(order_reference)`, `resume_recurring(order_reference)`, `remove_recurring(order_reference)` — POST to `https://api.wayforpay.com/regularApi` with `requestType`, `merchantAccount`, `merchantPassword` (= secret key), `orderReference`; `parse_response(.., "API", None)`.
  - `p2p_account(transfer: &AccountTransfer)`.
- [ ] **Step 1: Port tests** from `ExtraMethodsTest.php`, `RegularPaymentTest.php`, `P2pAccountTest.php`, remaining `HoldTest.php` cases; extend `requests_parity_test` to these scenarios.
- [ ] **Step 2: Run** the listed test targets. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: status, refund, settle, P2P and recurring operations`.

### Task 11: Currency rates

**Files:**
- Create: `src/service/currency_rates.rs`
- Test: `tests/currency_rates_test.rs`

**Interfaces:**
- Produces: `WayForPayService::get_currency_rates(&self, order_date: i64, currency: Option<&str>) -> Result<CurrencyRates, Error>` with private `validate_currency_rates_input`, `parse_currency_rates_response`, `build_currency_rates`, `normalize_currency_rates` ported from PHP (upper-case keys; `REASONCODE`/`reasonCode` and `REASON`/`reason` fallbacks; `RATESDATE` numeric check; a JSON string rate is an error because PHP accepts only int|float).
- [ ] **Step 1: Port** `CurrencyRatesTest.php`; parity scenarios for currency rates in `requests_parity_test`.
- [ ] **Step 2: Run** `cargo test --test currency_rates_test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: currency rates`.

### Task 12: MMS service

**Files:**
- Create: `src/mms.rs`
- Test: `tests/mms_partner_test.rs`, `tests/mms_merchant_test.rs`

**Interfaces:**
- Produces: `pub struct MmsService` with `new(signature: Arc<SignatureGenerator>, config: &WayForPayConfig)` and async methods `add_partner(&Partner)`, `partner_info(partner_code: &str)`, `update_partner(partner_code: &str, updates: &serde_json::Map<String, Value>)` (keeps only `ALLOWED_UPDATE_FIELDS` in the caller's key order, then `merchantAccount`, `merchantAccountEdit`, `merchantSignature`), `add_merchant(&Merchant)`, `merchant_info(merchant_account_info: &str, secret_key: &str)` (no signature, as in PHP), `merchant_balance(to_date: Option<&str>)` (signature first, then `toDate`; regex `^\d{2}\.\d{2}\.\d{4}$` with PHP `$` semantics), all `-> Result<Value, Error>`, posting to `https://api.wayforpay.com/mms/<endpoint>.php` with `parse_response(.., "MMS API", None)`.
- [ ] **Step 1: Port** `MmsPartnerTest.php`, `MmsMerchantTest.php`; parity scenarios for every MMS method.
- [ ] **Step 2: Run** `cargo test --test mms_partner_test --test mms_merchant_test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: MMS service`.

### Task 13: Webhook handling, event and controller

**Files:**
- Create: `src/service/webhook.rs`, `src/events.rs`, `src/webhook_controller.rs`
- Test: `tests/webhook_test.rs`, `tests/verify_form_and_webhook_fixes_test.rs` (webhook parts), `tests/webhook_parity_test.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, laravel::event::Event, laravel::queue::Queueable)] pub struct WayForPayCallbackReceived { pub data: serde_json::Value }`. If `Queueable` needs more derives or attributes, take them from the Laravel Rust queues docs (Context7) and record the decision in ADR 0012.
  - `WayForPayService::handle_webhook(&self, data: Value) -> Result<Value, Error>` — required fields (`merchantAccount, orderReference, transactionStatus, merchantSignature`: must exist, be scalar, not `""`; PHP `isset` also rejects `null`), signature over `WEBHOOK_SIGNATURE_FIELDS` via `to_php_string`, constant-time compare against `to_php_string(merchantSignature)`, `WayForPayCallbackReceived { data }.dispatch().await?`, then `build_webhook_response(order_reference, now_unix())`.
  - `pub(crate) fn build_webhook_response(&self, order_reference: &str, time: i64) -> Value` → `{"orderReference", "status": "accept", "time", "signature"}` in this order.
  - `WayForPayService::handle_webhook_request(&self, request: &Request) -> Result<Value, Error>` with `decode_webhook_payload(request) -> Value` ported branch by branch: (1) `all` = query params merged with form fields or JSON object (Laravel `$request->all()`), return if it has `merchantAccount`; (2) `json_decode(request.content())` if it is an array/object; (3) first key of `all`, `json_decode` it; (4) return `all`. Form fields come from parsing `request.content()` as `application/x-www-form-urlencoded`; PHP turns `.` and space in top-level keys into `_` and parses `a[b]` into nested arrays: port PHP `php_register_variable_ex` key mangling for branch 3 to match.
  - `pub async fn webhook_controller(request: Request, service: Inject<WayForPayService>) -> laravel::http::Response` returning JSON 200 with the response; `Error::SignatureMismatch` → 403 `{"status":"error","message":"Invalid signature"}`; other `is_wayforpay_exception()` → 400 `{"status":"error","message": <message>}`; any other error propagates (500), as in PHP.
  - The application registers the route itself, as in PHP: `route.post("wayforpay/callback", wayforpay_laravel::webhook_controller)` in `src/routes/api.rs` (api group: no session, no CSRF).
- [ ] **Step 1: Write tests.** `webhook_matches_php` iterates `fixture("webhook/*.json")`: registers the route in a test app, posts `raw_body` with `content_type`, asserts status and the response with `time` and `signature` removed, and `events.assert_dispatched_times::<WayForPayCallbackReceived>(n)`. Port `WebhookTest.php` and webhook cases of `VerifyFormAndWebhookFixesTest.php`. Add `webhook_signature_accepts_int_float_and_string_amounts` (fixtures for `100`, `100.5`, `"100.00"`), `webhook_empty_body_returns_400`, `webhook_multipart_returns_400`, `response_signature_matches_php` (`build_webhook_response("ORD123", 1700000000)` equals the PHP fixture value).
- [ ] **Step 2: Run** `cargo test --test webhook_test --test webhook_parity_test --test verify_form_and_webhook_fixes_test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: webhook handling, callback event and controller`.

### Task 14: Facades and the install command

**Files:**
- Create: `src/facades.rs`, `src/commands.rs`
- Modify: `src/provider.rs` (register commands), `src/lib.rs` (re-exports)
- Test: `tests/facade_test.rs`, `tests/install_command_test.rs`

**Interfaces:**
- Produces:
  - `pub struct WayForPay;` with one associated `async fn` per `WayForPayService` public method, same parameters, body `laravel::resolve::<WayForPayService>().await?.<method>(..).await` (sync methods resolve then call). Usage reads like PHP: `WayForPay::purchase(&tx, None, None).await?`.
  - `pub struct Mms;` likewise for `MmsService`; `pub type WayForPayMms = Mms;` (PHP has both facades on `wayforpay.mms`).
  - `#[command("wayforpay:install")] pub async fn install(console: &mut Console)` — appends the six variables with PHP's defaults to `.env.example` if missing (`WAYFORPAY_MERCHANT_ACCOUNT=`, `WAYFORPAY_SECRET_KEY=`, `WAYFORPAY_MERCHANT_DOMAIN=`, `WAYFORPAY_TIMEOUT=30`, `WAYFORPAY_HOLD_TIMEOUT=`, `WAYFORPAY_DEBUG=false`) and prints one line per variable added. This is the Laravel Rust counterpart of `vendor:publish --tag=wayforpay-config` (ADR 0013).
- [ ] **Step 1: Port** `FacadeTest.php` (calls through `WayForPay::` and `Mms::` with `client::fake()`); write `install_adds_missing_variables_once` (run twice, each variable appears once).
- [ ] **Step 2: Run** `cargo test --test facade_test --test install_command_test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: facades and wayforpay:install command`.

### Task 15: Full flow, documentation and release dry run

**Files:**
- Create: `tests/full_flow_test.rs`, `docs/adr/0001…0010` (ported, English), `docs/adr/0011-rust-type-system-replaces-runtime-type-checks.md`, `docs/adr/0012-queueable-callback-event.md`, `docs/adr/0013-install-command-instead-of-vendor-publish.md`, `docs/adr/README.md`, `UPGRADE.md`
- Modify: `README.md`

**Interfaces:**
- Consumes: everything above.
- [ ] **Step 1: Port** `FullFlowTest.php`.
- [ ] **Step 2: Count tests.** Run `cargo test 2>&1 | grep -E "^test result"` and sum `passed`. Expected: at least 276 ported tests plus parity tests, 0 failed. Compare the list of PHP test names (`grep -rhoE "(it|test)\('[^']+'" ../wayforpay-laravel/tests`) with Rust test names and list any PHP test without a Rust counterpart; there must be none.
- [ ] **Step 3: Write `README.md`** in English mirroring the PHP README sections: installation (`cargo add wayforpay-laravel`, provider in `src/app.rs`, `laravel wayforpay:install`), configuration (env table), every method with a Rust example, webhook route and listener example (`#[listener] async fn on_payment(event: Event<WayForPayCallbackReceived>)`), testing with `client::fake()`, differences from PHP (facade call syntax, `Value` results, no `vendor:publish`).
- [ ] **Step 4: Release dry run.** `cargo publish --dry-run`. Expected: success. Do not publish without the owner's approval.
- [ ] **Step 5: Commit** `docs: README, ADRs and full-flow test`.

---

## Self-Review Notes

- Spec coverage: every public method in `WayForPayInterface` (24) and `MmsServiceInterface` (6), plus `verifyCard`, `getVerifyFormData`, `handleWebhook*`, all DTOs, enums, exceptions, config keys, facades, the event and the controller are owned by Tasks 3–14.
- Not ported on purpose: PHP runtime type checks that Rust's type system makes impossible to trigger (`All items must be instances of Product`); recorded in ADR 0011.
- Open framework questions to settle inside the owning task with Context7 `/laravel/rust-framework`: the request-context setter (Task 6), derives required by `Queueable` (Task 13).
