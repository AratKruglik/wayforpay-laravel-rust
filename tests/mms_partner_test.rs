mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::{CompensationAccount, CompensationCard, CompensationCardInit, Partner, PartnerInit};
use wayforpay_laravel::mms::MmsService;

fn fake(body: Value) -> HttpFake {
    client::fake().with("api.wayforpay.com/mms/*", client::response().json(body))
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn partner(init: PartnerInit) -> Partner {
    Partner::new(PartnerInit {
        partner_code: "partner_001".into(),
        site: "https://partner.com".into(),
        phone: "+380501234567".into(),
        email: "partner@example.com".into(),
        ..init
    })
    .unwrap()
}

#[laravel::test(app = common::create)]
async fn add_partner_sends_correct_request(app: Application) {
    let http = fake(json!({
        "reason": "Ok",
        "reasonCode": 1100,
        "merchantAccount": "partner_001",
        "secretKey": "generated_secret_key",
    }));
    let service = app.resolve::<MmsService>().await;

    let response = service.add_partner(&partner(PartnerInit::default())).await.unwrap();

    assert_eq!(response["reasonCode"], 1100);
    assert_eq!(response["merchantAccount"], "partner_001");
    assert_eq!(response["secretKey"], "generated_secret_key");
    http.assert_sent(|request| {
        let data = body(request);
        request.url().contains("addPartner.php")
            && data["merchantAccount"] == "test_merch_n1"
            && data["partnerCode"] == "partner_001"
            && data["phone"] == "+380501234567"
            && data["email"] == "partner@example.com"
            && data["site"] == "https://partner.com"
            && data
                .get("merchantSignature")
                .is_some_and(|signature| !signature.is_null())
    });
}

#[laravel::test(app = common::create)]
async fn add_partner_sends_compensation_card_data(app: Application) {
    let http = fake(json!({"reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    let card = CompensationCard::new(CompensationCardInit {
        card_number: "4111111111111111".into(),
        exp_month: Some("12".into()),
        exp_year: Some("25".into()),
        cvv: Some("123".into()),
        holder_name: Some("John Doe".into()),
    })
    .unwrap();
    service
        .add_partner(&partner(PartnerInit {
            compensation_card: Some(card),
            ..Default::default()
        }))
        .await
        .unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        data["compensationCardNumber"] == "4111111111111111"
            && data["compensationCardExpMonth"] == "12"
            && data["compensationCardExpYear"] == "25"
            && data["compensationCardCvv"] == "123"
            && data["compensationCardHolder"] == "John Doe"
    });
}

#[laravel::test(app = common::create)]
async fn add_partner_sends_compensation_account_data(app: Application) {
    let http = fake(json!({"reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    let account = CompensationAccount::new(
        "UA213223130000026007233566001",
        "12345678",
        "Test Company",
        Some("305299".into()),
    )
    .unwrap();
    service
        .add_partner(&partner(PartnerInit {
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
            && data["compensationAccountMfo"] == "305299"
    });
}

#[laravel::test(app = common::create)]
async fn partner_info_sends_correct_request_and_returns_partner_data(app: Application) {
    let http = fake(json!({
        "reason": "Ok",
        "reasonCode": 1100,
        "merchantAccount": "partner_001",
        "partnerCode": "partner_001",
        "partnerStatus": "Active",
        "site": "https://partner.com",
        "phone": "+380501234567",
        "email": "partner@example.com",
    }));
    let service = app.resolve::<MmsService>().await;

    let response = service.partner_info("partner_001").await.unwrap();

    assert_eq!(response["partnerStatus"], "Active");
    assert_eq!(response["partnerCode"], "partner_001");
    http.assert_sent(|request| {
        let data = body(request);
        request.url().contains("partnerInfo.php")
            && data["merchantAccount"] == "test_merch_n1"
            && data["partnerCode"] == "partner_001"
            && data
                .get("merchantSignature")
                .is_some_and(|signature| !signature.is_null())
    });
}

#[laravel::test(app = common::create)]
async fn update_partner_maps_partner_code_to_merchant_account_edit(app: Application) {
    let http = fake(json!({"merchantAccount": "partner_001", "reason": "update", "reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    let updates = json!({"phone": "+380509999999", "email": "new@example.com"});
    let response = service
        .update_partner("partner_001", updates.as_object().unwrap())
        .await
        .unwrap();

    assert_eq!(response["reason"], "update");
    assert_eq!(response["reasonCode"], 1100);
    http.assert_sent(|request| {
        let data = body(request);
        request.url().contains("updatePartner.php")
            && data["merchantAccount"] == "test_merch_n1"
            && data["merchantAccountEdit"] == "partner_001"
            && data["phone"] == "+380509999999"
            && data["email"] == "new@example.com"
            && data
                .get("merchantSignature")
                .is_some_and(|signature| !signature.is_null())
            && data.get("partnerCode").is_none()
    });
}

#[laravel::test(app = common::create)]
async fn mms_service_throws_exception_on_api_error(app: Application) {
    let _http = fake(json!({"reason": "Signature mismatch", "reasonCode": 1124}));
    let service = app.resolve::<MmsService>().await;

    let err = service.partner_info("partner_001").await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }), "{err:?}");
    assert_eq!(err.to_string(), "Signature mismatch");
}

#[laravel::test(app = common::create)]
async fn mms_service_throws_exception_on_http_failure(app: Application) {
    let _http = client::fake().with(
        "api.wayforpay.com/mms/*",
        client::response().status(500).body("Server Error".to_string()),
    );
    let service = app.resolve::<MmsService>().await;

    let err = service.partner_info("partner_001").await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }), "{err:?}");
    assert_eq!(err.to_string(), "MMS API request failed");
}

#[laravel::test(app = common::create)]
async fn add_partner_sends_compensation_card_token(app: Application) {
    let http = fake(json!({"reasonCode": 1100}));
    let service = app.resolve::<MmsService>().await;

    service
        .add_partner(&partner(PartnerInit {
            compensation_card_token: Some("tok_abc123".into()),
            ..Default::default()
        }))
        .await
        .unwrap();

    http.assert_sent(|request| body(request)["compensationCardToken"] == "tok_abc123");
}
