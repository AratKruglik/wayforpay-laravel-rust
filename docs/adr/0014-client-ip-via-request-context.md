# 14. Client IP via the request context

## Context

PHP `WayForPayService::charge()` sends `clientIpAddress` from `request()->ip()` when the transaction has a client. In the PHP console there is no real request, so Laravel returns `127.0.0.1`. Laravel Rust has no global current request, so service methods called from a handler, a job, a command or a workflow cannot ask for the request's IP.

## Decision

`http::middleware::CaptureClientIp`, a middleware that `WayForPayServiceProvider` appends to the `web` and `api` groups, stores `request.ip().to_string()` with `laravel::context::add_hidden("wayforpay.client_ip", ..)`. `current_client_ip()` reads it back with `laravel::context::get_hidden`. Hidden context values stay out of every log line, which matters because an IP address is personal data. No `task_local!` is needed.

Hidden values are only readable with `get_hidden`; `context::get` reads the logged values and would always return `None` here.

## Consequences

- In a request through the `web` or `api` group, `charge` sends the client's IP, as PHP does.
- In a command, job or workflow the context has no such key, so `current_client_ip()` returns `None` and `charge` falls back to `127.0.0.1`, like the PHP console.
- With no context at all (a raw `tokio::spawn`, a plain unit test), the context helpers would panic; `current_client_ip()` checks `Context::current()` first and returns `None` instead.
- Routes outside the `web` and `api` groups do not run the middleware; they also get `127.0.0.1`.
