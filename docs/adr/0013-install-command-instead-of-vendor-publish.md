# 13. Install command instead of `vendor:publish`

## Context

The PHP service provider calls `publishes()` so that `php artisan vendor:publish --tag=wayforpay-config` copies `config/wayforpay.php` into the application. Laravel Rust has no `vendor:publish` and no config files to copy: a package declares its config as a `Section` struct whose fields read environment variables, and the application needs only those variables.

## Decision

`wayforpay:install` (a `#[command]` function, registered by `app.discover(env!("CARGO_CRATE_NAME"))` in `WayForPayServiceProvider::register`) appends the six variables of `Config/wayforpay.php` to `.env.example` in the application's base path, with the defaults of PHP's `env()` calls: `WAYFORPAY_MERCHANT_ACCOUNT=`, `WAYFORPAY_SECRET_KEY=`, `WAYFORPAY_MERCHANT_DOMAIN=`, `WAYFORPAY_TIMEOUT=30`, `WAYFORPAY_HOLD_TIMEOUT=`, `WAYFORPAY_DEBUG=false`.

- A variable the file already defines (any value) is left alone, so running the command again changes nothing.
- It prints one `Added <VARIABLE>=<default> to .env.example` line per variable it adds.
- A missing `.env.example` is created.
- It never touches `.env`: real secrets stay out of the command's reach.

## Consequences

- There is no config file to publish or to keep in sync with the package; the `WayForPayConfig` section reads the variables directly.
- Applications without `.env.example` get one containing only the WayForPay variables.
- Facade functions are async because `laravel::resolve` is; there is no counterpart to PHP's static call from sync code.
