# 12. Queueable callback event

## Context

PHP `WayForPayCallbackReceived` uses `Dispatchable` and `SerializesModels`, so an application can handle it with a
queued listener (`ShouldQueue`). In Laravel Rust, a `#[listener(queued)]` listener needs an event that derives
`Queueable`, because the queue stores the event.

## Decision

```rust
#[derive(Clone, Debug, Event, Queueable)]
pub struct WayForPayCallbackReceived {
    pub data: serde_json::Value,
}
```

`Queueable` generates its own storage: it stores each field through serde (`serde_json::Value` is `Serialize` and
`Deserialize`) and reads only the `default`, `rename` and `alias` serde attributes on fields. The struct needs no
`serde::Serialize` or `serde::Deserialize` derive, and the compiler did not ask for one, so the brief's serde derives
were left out. `Clone` and `Debug` let listeners and tests copy and print the payload.

## Consequences

- Applications can register both inline and queued listeners for the event, as in PHP.
- `data` holds the decoded webhook exactly as `handleWebhook` received it, with JSON number types kept.
- PHP lets a listener's exception propagate. A listener's `Error::WayForPay` or `Error::SignatureMismatch` makes
  `handle_webhook` return that error, so the handler answers 400 or 403 as for one the package raises. Any other
  listener error is returned as `Error::Dispatch`, and the handler passes that framework error on unchanged, so the
  response keeps whatever status the error carries (500 for a plain error).
