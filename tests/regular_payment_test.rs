mod common;

use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::service::WayForPayService;

#[laravel::test(app = common::create)]
async fn regular_api_methods_send_correct_request(app: Application) {
    let http = client::fake().with(
        "api.wayforpay.com/regularApi",
        client::response().json(json!({"reason": "Ok", "reasonCode": 1100})),
    );
    let service = app.resolve::<WayForPayService>().await;

    let response_suspend = service.suspend_recurring("ORD_REG").await.unwrap();
    assert_eq!(response_suspend["reason"], "Ok");

    let response_resume = service.resume_recurring("ORD_REG").await.unwrap();
    assert_eq!(response_resume["reason"], "Ok");

    let response_remove = service.remove_recurring("ORD_REG").await.unwrap();
    assert_eq!(response_remove["reason"], "Ok");

    let request_types = http
        .sent()
        .iter()
        .map(|request| {
            let data: Value = serde_json::from_slice(request.body()).unwrap();
            assert_eq!(data["merchantPassword"], "flk3409refn54t54t*FNJRET");
            assert_eq!(data["merchantAccount"], "test_merch_n1");
            assert_eq!(data["orderReference"], "ORD_REG");
            data["requestType"].as_str().unwrap().to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(request_types, ["SUSPEND", "RESUME", "REMOVE"]);
}
