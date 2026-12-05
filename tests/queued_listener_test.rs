mod common;

use laravel::event::{Event, Queued, listener};
use laravel::testing::prelude::*;
use serde_json::json;
use wayforpay_laravel::events::WayForPayCallbackReceived;

#[listener(queued)]
async fn on_callback(_event: Event<WayForPayCallbackReceived>) {}

fn app() -> Application {
    common::configure()
        .with_events(|events, _| {
            events.discover(env!("CARGO_CRATE_NAME"));
        })
        .create()
}

#[laravel::test(app = app)]
async fn callback_event_can_be_handled_by_a_queued_listener(_app: Application) {
    let queue = laravel::queue::fake();

    WayForPayCallbackReceived {
        data: json!({"orderReference": "ORD123", "amount": 100.5}),
    }
    .dispatch()
    .await
    .unwrap();

    queue.assert_pushed_where::<Queued<on_callback>>(|job| job.data["amount"] == 100.5);
}
