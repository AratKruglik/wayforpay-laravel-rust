# PHP parity fixtures

This Composer project runs the reference PHP package `aratkruglik/wayforpay-laravel` 3.2.0 inside Orchestra Testbench
and writes the JSON fixtures in `../../tests/fixtures/`. The fixtures are the source of truth for the Rust port: never
edit them by hand.

## Regenerate

```shell
cd tools/parity
composer install
vendor/bin/pest
```

Run the whole suite: it deletes `requests/`, `forms/`, `webhook/` and `webhook_errors/` first, so a filtered run leaves those
directories incomplete. `composer.json` pins the platform to PHP 8.2 so the lock file installs on the PHP version CI
uses.

## Environment

Every scenario runs in a fresh Testbench application with the package provider and this config, unless the scenario's
`config` says otherwise:

| key | value |
| --- | --- |
| `merchant_account` | `test_merch_n1` |
| `merchant_domain` | `www.market.ua` |
| `secret_key` | `flk3409refn54t54t*FNJRET` |
| `timeout` | `30` |
| `default_hold_timeout` | `null` |

Fixtures are written with `JSON_PRESERVE_ZERO_FRACTION`, so a PHP float `100.0` appears as `100.0` and a PHP int as
`100`. Raw strings (`sent[].body`, `fake_response.body`, `raw_body`, `html`) are byte-exact.

## Files

- `php_strings.json`: `[{input, php_string, json_encode}]`. `php_string` is `(string) $input` (arrays give `"Array"`),
  `json_encode` is `json_encode($input)` without flags.
- `parse_str.json`: `[{input, result}]`, where `result` is `json_encode` of `parse_str($input)` with
  `JSON_FORCE_OBJECT`, so PHP lists appear as objects keyed by index.
- `parse_str_limits.json`: `{max_input_vars, rows: [{input, result}]}` like `parse_str.json`, for inputs past
  `max_input_vars` and past the largest integer index.
- `json_decode_strings.json`: `[{json, php_string}]`, where `php_string` is `(string) json_decode($json, true)` for
  integers at and beyond the i64 range.
- `html.json`: `[{input, escaped}]`, where `escaped` is `htmlspecialchars($input, ENT_QUOTES, 'UTF-8')`.
- `filters.json`: `url` and `email` are `filter_var` results; `regex` lists `preg_match` results for every pattern in
  `src/Domain`, the service currency pattern and the MMS `toDate` pattern, including trailing-newline inputs. Entries
  for `/\D/` also carry `replaced`, the result of `preg_replace('/\D/', '', $input)`.
- `signatures.json`: `[{method, data, expected}]` for `SignatureGenerator` with the secret key above. `generate`
  takes `data` as a list; `generateResponseSignature` takes `data`'s values as positional arguments; every other
  method takes `data` as its array argument.
- `requests/<scenario>.json`: one server-to-server call.
  - `call`: the PHP method; `args`: its named arguments. DTO arguments hold the DTO's constructor arguments:
    `transaction` (plus `client` and `products`), `card`, `token`, `transfer`, `partner` / `merchant` (plus
    `compensationCard`, `compensationAccount`), and `products` for `settle`.
  - `fake_response`: the faked HTTP status and raw body.
  - `sent`: every request sent, with the raw body exactly as Laravel's HTTP client sent it.
  - `result`: the return value (`getCurrencyRates` gives `{ratesDate, rates}`), or `null`.
  - `error`: `{class, message}` plus `reason_code` and `response_data` for `WayForPayException`, or `null`.
  - `parseResponse` scenarios call `HandlesApiResponse::parseResponse` through a harness, because no public method
    passes `$returnKey`. `settle_error_non_product` cannot be expressed with a typed `Vec<Product>`.
- `forms/<scenario>.json`: `call` is `purchase`, `hold` or `verify`; `html` is its output and `form_data` the output of
  `data_call` (`getPurchaseFormData`, `getHoldFormData`, `getVerifyFormData`) with the same arguments.
- `webhook/<scenario>.json`: a raw body posted to `WebhookController` at `POST /wayforpay/webhook` with all
  middleware disabled, so application middleware such as `ConvertEmptyStringsToNull` does not alter the payload.
  `response_without_time` is the JSON response without `time` and `signature`; `dispatched` and `event_data`
  describe `WayForPayCallbackReceived`. `json_depth_512` nests a value as deep as `json_decode` allows (511 arrays and
  objects); `json_depth_513` goes one level deeper.
- `webhook_errors/<scenario>.json`: posted the same way, with a real `WayForPayCallbackReceived` listener instead of
  `Event::fake`. `listener` is the `{class, message}` the listener throws, or `null`. `response` is the JSON body, or
  `null` for a 500, whose body is Laravel's error page; `exception` is then the `{class, message}` that caused it.
  `dispatched` says whether the listener ran.

## How webhook bodies reach the controller

The generator rebuilds each request the way the PHP SAPI would fill it from the raw body:

| content type | `$request->request` (`$_POST`) | `$request->getContent()` |
| --- | --- | --- |
| `application/json` | empty; Laravel decodes the JSON body itself | raw body |
| `application/x-www-form-urlencoded` | `parse_str($rawBody)` (`.` and spaces in names become `_`) | raw body |
| `multipart/form-data` | each part's `name` / value pair, with the same name mangling | empty string |
| none or `text/plain` | empty | raw body |
