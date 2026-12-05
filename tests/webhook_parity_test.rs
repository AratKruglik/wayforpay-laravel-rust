mod common;

use laravel::event;
use laravel::testing::prelude::*;
use serde_json::Value;
use wayforpay_laravel::SignatureGenerator;
use wayforpay_laravel::events::WayForPayCallbackReceived;
use wayforpay_laravel::php::json_encode;

const SECRET: &str = "flk3409refn54t54t*FNJRET";

fn webhook_fixture_names() -> Vec<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/webhook");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(names.iter().all(|name| name.ends_with(".json")), "{names:?}");
    names
}

fn text<'a>(fixture: &'a Value, key: &str, name: &str) -> &'a str {
    fixture[key]
        .as_str()
        .unwrap_or_else(|| panic!("{name}: `{key}` must be a string"))
}

#[laravel::test(app = common::webhook_app)]
async fn webhook_matches_php(app: Application) {
    let names = webhook_fixture_names();
    assert!(names.len() >= 35, "{}", names.len());

    for name in &names {
        let fixture = common::fixture(&format!("webhook/{name}"));
        let keys: Vec<&String> = fixture.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            [
                "content_type",
                "raw_body",
                "status",
                "response_without_time",
                "dispatched",
                "event_data"
            ],
            "{name}: unknown fixture shape"
        );
        let content_type = text(&fixture, "content_type", name);
        let raw_body = text(&fixture, "raw_body", name).to_owned();
        let status = fixture["status"].as_u64().unwrap_or_else(|| panic!("{name}: status"));
        let dispatched = fixture["dispatched"]
            .as_bool()
            .unwrap_or_else(|| panic!("{name}: dispatched"));

        let events = event::fake();
        let mut request = app.post(common::WEBHOOK_PATH).body(raw_body);
        if !content_type.is_empty() {
            request = request.header("content-type", content_type);
        }
        let response = request.await;

        response.assert_status(u16::try_from(status).unwrap());
        let mut json = response.json();
        assert_eq!(
            response.text(),
            json_encode(&json),
            "{name}: body bytes as PHP json_encode writes them"
        );
        response.assert_header("content-type", "application/json");
        if status == 200 {
            let body = json.as_object_mut().unwrap();
            let time = body.remove("time").unwrap_or_else(|| panic!("{name}: time"));
            let signature = body.remove("signature").unwrap_or_else(|| panic!("{name}: signature"));
            let expected = SignatureGenerator::new(SECRET).generate_response_signature(
                body["orderReference"].as_str().unwrap(),
                "accept",
                time.as_i64().unwrap(),
            );
            assert_eq!(signature, expected, "{name}: response signature");
        }
        assert_eq!(json, fixture["response_without_time"], "{name}: response");
        assert_eq!(
            serde_json::to_string(&json).unwrap(),
            serde_json::to_string(&fixture["response_without_time"]).unwrap(),
            "{name}: response key order"
        );

        events.assert_dispatched_times::<WayForPayCallbackReceived>(usize::from(dispatched));
        let recorded: Vec<Value> = events
            .dispatched::<WayForPayCallbackReceived>()
            .iter()
            .map(|event| event.data.clone())
            .collect();
        if dispatched {
            assert_eq!(recorded[0], fixture["event_data"], "{name}: event data");
            assert_eq!(
                serde_json::to_string(&recorded[0]).unwrap(),
                serde_json::to_string(&fixture["event_data"]).unwrap(),
                "{name}: event data key order and number types"
            );
        } else {
            assert!(fixture["event_data"].is_null(), "{name}: event_data");
        }
    }
}

/// `json_decode` accepts PHP's 511 levels of nesting; the deepest payload must fit the 2 MiB stack a tokio worker gets
/// by default, even in a debug build.
#[test]
fn deepest_accepted_payload_fits_a_default_tokio_worker_stack() {
    let fixture = common::fixture("webhook/json_depth_512.json");
    let raw_body = text(&fixture, "raw_body", "json_depth_512").to_owned();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_stack_size(2 * 1024 * 1024)
        .enable_all()
        .build()
        .unwrap();

    let status = runtime.block_on(async {
        tokio::spawn(async move {
            let response = common::webhook_app()
                .post(common::WEBHOOK_PATH)
                .header("content-type", "application/json")
                .body(raw_body)
                .await;
            response.status().as_u16()
        })
        .await
        .unwrap()
    });

    assert_eq!(status, 200);
}
