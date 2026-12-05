mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::service::WayForPayService;

fn fake() -> HttpFake {
    client::fake().with(
        "api.wayforpay.com/api",
        client::response().json(json!({"transactionStatus": "Approved", "reasonCode": 1100})),
    )
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

#[laravel::test(app = common::create)]
async fn settle_sends_correct_request(app: Application) {
    let http = fake();
    let service = app.resolve::<WayForPayService>().await;

    let response = service.settle("ORD_AUTH", 100.0, "UAH", None).await.unwrap();

    assert_eq!(response["transactionStatus"], "Approved");
    http.assert_sent(|request| {
        let data = body(request);
        data["transactionType"] == "SETTLE" && data["orderReference"] == "ORD_AUTH"
    });
}

#[laravel::test(app = common::create)]
async fn p2p_credit_sends_correct_request(app: Application) {
    let http = fake();
    let service = app.resolve::<WayForPayService>().await;

    let response = service
        .p2p_credit("ORD_P2P", 500.0, "UAH", "4111111111111111", None)
        .await
        .unwrap();

    assert_eq!(response["transactionStatus"], "Approved");
    http.assert_sent(|request| {
        let data = body(request);
        data["transactionType"] == "P2P_CREDIT"
            && data["cardBeneficiary"] == "4111111111111111"
            && data["rec2Token"].is_null()
            && data.get("rec2Token").is_some()
    });
}
