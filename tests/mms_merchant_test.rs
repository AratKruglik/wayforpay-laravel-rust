mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::{CompensationAccount, Merchant, MerchantInit};
use wayforpay_laravel::mms::MmsService;

fn fake(body: Value) -> HttpFake {
    client::fake().with("api.wayforpay.com/mms/*", client::response().json(body))
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn merchant(init: MerchantInit) -> Merchant {
    Merchant::new(MerchantInit {
        site: "https://shop.com".into(),
        phone: "+380501234567".into(),
        email: "shop@example.com".into(),
        ..init
    })
    .unwrap()
}

#[laravel::test(app = common::create)]
async fn add_merchant_sends_correct_request(app: Application) {
    let http = fake(json!({
        "reason": "Ok",
        "reasonCode": 1100,
        "merchantAccount": "new_shop_account",
        "secretKey": "new_shop_secret",
    }));
    let service = app.resolve::<MmsService>().await;

    let response = service
        .add_merchant(&merchant(MerchantInit {
            description: Some("My shop".into()),
            ..Default::default()
        }))
        .await
        .unwrap();

    assert_eq!(response["merchantAccount"], "new_shop_account");
    assert_eq!(response["secretKey"], "new_shop_secret");
    assert_eq!(response["reasonCode"], 1100);
    http.assert_sent(|request| {
        let data = body(request);
        request.url().contains("addMerchant.php")
            && data["merchantAccount"] == "test_merch_n1"
            && data["site"] == "https://shop.com"
            && data["phone"] == "+380501234567"
            && data["email"] == "shop@example.com"
            && data["description"] == "My shop"
            && data
                .get("merchantSignature")
                .is_some_and(|signature| !signature.is_null())
    });
}

#[laravel::test(app = common::create)]
async fn add_merchant_sends_compensation_card_token(app: Application) {
    let http = fake(json!({"reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    service
        .add_merchant(&merchant(MerchantInit {
            compensation_card_token: Some("tok_abc123".into()),
            ..Default::default()
        }))
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["compensationCardToken"] == "tok_abc123");
}

#[laravel::test(app = common::create)]
async fn merchant_info_sends_secret_key_directly_without_hmac(app: Application) {
    let http = fake(json!({
        "reason": "Ok",
        "reasonCode": 1100,
        "merchantAccount": "sub_merchant_001",
        "site": "https://sub-shop.com",
        "status": "Active",
    }));
    let service = app.resolve::<MmsService>().await;

    let response = service
        .merchant_info("sub_merchant_001", "sub_merchant_secret_key")
        .await
        .unwrap();

    assert_eq!(response["merchantAccount"], "sub_merchant_001");
    assert_eq!(response["status"], "Active");
    http.assert_sent(|request| {
        let data = body(request);
        request.url().contains("merchantInfo.php")
            && data["merchantAccount"] == "test_merch_n1"
            && data["merchantAccountInfo"] == "sub_merchant_001"
            && data["secretKey"] == "sub_merchant_secret_key"
            && data.get("merchantSignature").is_none()
    });
}

#[laravel::test(app = common::create)]
async fn merchant_balance_sends_correct_request(app: Application) {
    let http = fake(json!({
        "reason": "Ok",
        "reasonCode": 1100,
        "merchantAccount": "test_merch_n1",
        "balance_UAH": 15000.50,
    }));
    let service = app.resolve::<MmsService>().await;

    let response = service.merchant_balance(None).await.unwrap();

    assert_eq!(response["balance_UAH"], 15000.50);
    assert_eq!(response["reasonCode"], 1100);
    http.assert_sent(|request| {
        let data = body(request);
        request.url().contains("merchantBalance.php")
            && data["merchantAccount"] == "test_merch_n1"
            && data
                .get("merchantSignature")
                .is_some_and(|signature| !signature.is_null())
            && data.get("toDate").is_none()
    });
}

#[laravel::test(app = common::create)]
async fn merchant_balance_sends_to_date_when_provided(app: Application) {
    let http = fake(json!({"reasonCode": 1100, "balance_UAH": 10000.00}));
    let service = app.resolve::<MmsService>().await;

    service.merchant_balance(Some("05.04.2018")).await.unwrap();

    http.assert_sent(|request| body(request)["toDate"] == "05.04.2018");
}

#[laravel::test(app = common::create)]
async fn add_merchant_with_compensation_account(app: Application) {
    let http = fake(json!({"reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    let account = CompensationAccount::new("UA213223130000026007233566001", "12345678", "Test Company", None).unwrap();
    service
        .add_merchant(&merchant(MerchantInit {
            compensation_account: Some(account),
            ..Default::default()
        }))
        .await
        .unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        data["compensationAccountIban"] == "UA213223130000026007233566001"
            && data["compensationAccountOkpo"] == "12345678"
            && data["compensationAccountName"] == "Test Company"
    });
}

#[laravel::test(app = common::create)]
async fn merchant_balance_rejects_malformed_to_date_before_sending(app: Application) {
    let http = fake(json!({"reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    for to_date in ["2026-12-01", "01.12.2026\n\n", "٠١.١٢.٢٠٢٦"] {
        let err = service.merchant_balance(Some(to_date)).await.unwrap_err();

        assert!(matches!(err, Error::InvalidArgument(_)), "{to_date:?}: {err:?}");
        assert_eq!(err.to_string(), "toDate must be in dd.mm.yyyy format");
    }
    assert!(http.sent().is_empty());
}
