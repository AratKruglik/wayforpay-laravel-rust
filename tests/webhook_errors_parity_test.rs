mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::event::{Event, listener};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::events::WayForPayCallbackReceived;
use wayforpay_laravel::php::json_encode;

/// The exception the PHP listener threw for the fixture being replayed, as `(class, message)`.
static LISTENER_ERROR: Mutex<Option<(String, String)>> = Mutex::new(None);
static LISTENER_CALLS: AtomicUsize = AtomicUsize::new(0);

#[listener]
async fn on_callback(_event: Event<WayForPayCallbackReceived>) -> laravel::Result<()> {
    LISTENER_CALLS.fetch_add(1, Ordering::SeqCst);
    let Some((class, message)) = LISTENER_ERROR.lock().unwrap().clone() else {
        return Ok(());
    };
    Err(match class.as_str() {
        "WayForPayException" => Error::WayForPay {
            message,
            reason_code: None,
            response_data: json!({}),
            source: None,
        }
        .into(),
        "SignatureMismatchException" => Error::SignatureMismatch(message).into(),
        "RuntimeException" => laravel::Error::msg(message),
        other => panic!("no Rust listener error for {other}"),
    })
}

fn app() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.discover(env!("CARGO_CRATE_NAME"));
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post(
                    "/wayforpay/callback",
                    wayforpay_laravel::http::handlers::webhook::handle,
                );
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn webhook_errors_match_php(app: Application) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/webhook_errors");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 7, "{names:?}");

    for name in &names {
        let fixture = common::fixture(&format!("webhook_errors/{name}"));
        let content_type = fixture["content_type"].as_str().unwrap();
        let status = u16::try_from(fixture["status"].as_u64().unwrap()).unwrap();
        *LISTENER_ERROR.lock().unwrap() = match &fixture["listener"] {
            Value::Null => None,
            listener => Some((
                listener["class"].as_str().unwrap().to_owned(),
                listener["message"].as_str().unwrap().to_owned(),
            )),
        };
        LISTENER_CALLS.store(0, Ordering::SeqCst);

        let response = app
            .post(common::WEBHOOK_PATH)
            .header("content-type", content_type)
            .body(fixture["raw_body"].as_str().unwrap().to_owned())
            .await;

        response.assert_status(status);
        if status == 500 {
            // PHP's 500 body is Laravel's error page; the error that caused it must carry PHP's exception message.
            assert_eq!(
                response.json()["message"],
                fixture["exception"]["message"],
                "{name}: error message"
            );
        } else {
            response.assert_header("content-type", "application/json");
            assert_eq!(response.text(), json_encode(&fixture["response"]), "{name}: body bytes");
        }
        assert_eq!(
            LISTENER_CALLS.load(Ordering::SeqCst),
            usize::from(fixture["dispatched"].as_bool().unwrap()),
            "{name}: listener calls"
        );
    }
}
