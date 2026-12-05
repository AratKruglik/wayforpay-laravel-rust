mod common;

use hmac::{Hmac, KeyInit, Mac};
use laravel::testing::prelude::*;
use md5::Md5;
use wayforpay_laravel::Error;
use wayforpay_laravel::service::WayForPayService;

#[laravel::test(app = common::create)]
async fn get_verify_form_data_contains_return_url_service_url_amount_0_and_payment_system_lookup_card(
    app: Application,
) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_verify_form_data(
            "ORD_VERIFY_1",
            "https://shop.example.com/return",
            Some("https://shop.example.com/service"),
            None,
        )
        .unwrap();

    assert_eq!(form_data["returnUrl"], "https://shop.example.com/return");
    assert_eq!(form_data["serviceUrl"], "https://shop.example.com/service");
    assert_eq!(form_data["amount"], 0);
    assert_eq!(form_data["paymentSystem"], "lookupCard");
    assert!(form_data.get("merchantSignature").is_some());
}

#[laravel::test(app = common::create)]
async fn get_verify_form_data_without_service_url_omits_the_key(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_verify_form_data("ORD_VERIFY_NO_SERVICE", "https://shop.example.com/return", None, None)
        .unwrap();

    assert!(form_data.get("serviceUrl").is_none());
}

#[laravel::test(app = common::create)]
async fn get_verify_form_data_merchant_signature_is_unaffected_by_return_url_and_service_url(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_verify_form_data(
            "ORD_VERIFY_SIG",
            "https://shop.example.com/return",
            Some("https://shop.example.com/service"),
            None,
        )
        .unwrap();

    let mut mac = Hmac::<Md5>::new_from_slice(b"flk3409refn54t54t*FNJRET").unwrap();
    mac.update(b"test_merch_n1;www.market.ua;ORD_VERIFY_SIG;0;UAH");
    let expected: String = mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();

    assert_eq!(form_data["merchantSignature"], expected);
}

#[laravel::test(app = common::create)]
async fn verify_renders_html_form_posting_to_the_verify_endpoint_not_pay(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let html = service
        .verify("ORD_VERIFY_HTML", "https://shop.example.com/return", None, None)
        .unwrap();

    assert!(html.contains("action=\"https://secure.wayforpay.com/verify\""));
    assert!(!html.contains("action=\"https://secure.wayforpay.com/pay\""));
    assert!(html.contains("name=\"paymentSystem\""));
    assert!(html.contains("value=\"lookupCard\""));
}

#[laravel::test(app = common::create)]
#[allow(deprecated)]
async fn verify_card_throws_logic_exception_pointing_to_the_replacement_api(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service.verify_card("ORD_LEGACY", None).unwrap_err();

    assert!(matches!(err, Error::Logic(_)));
    assert!(err.to_string().contains("getVerifyFormData"));
    assert!(err.to_string().contains("verify"));
    assert_eq!(
        err.to_string(),
        "verifyCard() cannot work: POST /verify is a browser form endpoint and returns no \"url\". \
         Use getVerifyFormData($orderReference, $returnUrl, $serviceUrl) and submit it as an HTML form."
    );
}
