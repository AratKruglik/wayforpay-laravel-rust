mod common;

use laravel::testing::prelude::*;
use wayforpay_laravel::Error;
use wayforpay_laravel::domain::{Product, Transaction, TransactionInit};
use wayforpay_laravel::service::WayForPayService;

const HOLD_TIMEOUT_NOT_ALLOWED: &str =
    "holdTimeout is only supported for hold (AUTH) operations. Use hold(), getHoldFormData() or holdCharge().";

fn transaction(order_reference: &str, hold_timeout: Option<i64>) -> Transaction {
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: order_reference.into(),
        amount: 100.0,
        currency: "UAH".into(),
        order_date: 1415379863,
        hold_timeout,
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Item", 100.0, 1).unwrap());
    transaction
}

fn make_hold_transaction() -> Transaction {
    transaction("ORD_HOLD", Some(604800))
}

fn make_sale_transaction() -> Transaction {
    transaction("ORD_SALE", None)
}

fn app_with_default_hold_timeout() -> Application {
    common::configure().with_env("WAYFORPAY_HOLD_TIMEOUT", "86400").create()
}

#[laravel::test(app = common::create)]
async fn get_hold_form_data_contains_merchant_transaction_type_auth_and_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_hold_form_data(&make_hold_transaction(), None, None)
        .unwrap();

    assert_eq!(form_data["merchantTransactionType"], "AUTH");
    assert_eq!(form_data["holdTimeout"], 604800);
}

#[laravel::test(app = common::create)]
async fn hold_returns_html_containing_hidden_input_for_merchant_transaction_type_auth(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let html = service.hold(&make_hold_transaction(), None, None).unwrap();

    assert!(html.contains("name=\"merchantTransactionType\""));
    assert!(html.contains("value=\"AUTH\""));
}

#[laravel::test(app = common::create)]
async fn merchant_signature_from_get_hold_form_data_equals_merchant_signature_from_get_purchase_form_data_on_an_equivalent_non_hold_transaction(
    app: Application,
) {
    let service = app.resolve::<WayForPayService>().await;

    let hold_form_data = service
        .get_hold_form_data(&make_hold_transaction(), None, None)
        .unwrap();
    let purchase_form_data = service
        .get_purchase_form_data(&transaction("ORD_HOLD", None), None, None)
        .unwrap();

    assert_eq!(
        hold_form_data["merchantSignature"],
        purchase_form_data["merchantSignature"]
    );
    assert!(purchase_form_data.get("merchantTransactionType").is_none());
}

#[laravel::test(app = app_with_default_hold_timeout)]
async fn config_default_hold_timeout_does_not_break_plain_purchase_charge_or_create_invoice(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    service
        .get_purchase_form_data(&make_sale_transaction(), None, None)
        .unwrap();
    service.purchase(&make_sale_transaction(), None, None).unwrap();
}

#[laravel::test(app = common::create)]
async fn get_purchase_form_data_throws_when_transaction_carries_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .get_purchase_form_data(&make_hold_transaction(), None, None)
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains(HOLD_TIMEOUT_NOT_ALLOWED));
}

#[laravel::test(app = common::create)]
async fn purchase_throws_when_transaction_carries_hold_timeout(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let err = service.purchase(&make_hold_transaction(), None, None).unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert!(err.to_string().contains(HOLD_TIMEOUT_NOT_ALLOWED));
}

#[laravel::test(app = common::create)]
async fn regression_get_purchase_form_data_contains_no_merchant_transaction_type_key(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let form_data = service
        .get_purchase_form_data(&make_sale_transaction(), None, None)
        .unwrap();

    assert!(form_data.get("merchantTransactionType").is_none());
}
