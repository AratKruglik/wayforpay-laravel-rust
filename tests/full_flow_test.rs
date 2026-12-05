mod common;

use laravel::testing::prelude::*;
use wayforpay_laravel::domain::{Client, ClientInit, Product, Transaction, TransactionInit};
use wayforpay_laravel::service::WayForPayService;

#[laravel::test(app = common::create)]
async fn purchase_with_full_options_generates_correct_form_data(app: Application) {
    let service = app.resolve::<WayForPayService>().await;

    let client = Client::new(ClientInit {
        name_first: Some("John".into()),
        email: Some("john@doe.com".into()),
        ..Default::default()
    })
    .unwrap();
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "FULL_ORD".into(),
        amount: 500.0,
        currency: "UAH".into(),
        order_date: 1234567890,
        client: Some(client),
        payment_systems: Some("card;googlePay".into()),
        regular_mode: Some("monthly".into()),
        regular_amount: Some(500.0),
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Sub", 500.0, 1).unwrap());

    let form_data = service.get_purchase_form_data(&transaction, None, None).unwrap();

    assert_eq!(form_data["merchantAccount"], "test_merch_n1");
    assert_eq!(form_data["paymentSystems"], "card;googlePay");
    assert_eq!(form_data["regularMode"], "monthly");
    assert_eq!(form_data["clientFirstName"], "John");
    assert_eq!(form_data["regularAmount"], 500.0);
    assert_eq!(form_data["amount"], 500.0);
    assert_eq!(form_data["currency"], "UAH");
}
