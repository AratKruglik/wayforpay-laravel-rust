mod common;

use std::sync::Arc;

use laravel::container::Inject;
use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::config::WayForPayConfig;
use wayforpay_laravel::domain::{
    AccountTransfer, AccountTransferInit, Card, CardToken, Client, ClientInit, CompensationAccount, CompensationCard,
    CompensationCardInit, Merchant, MerchantInit, Partner, PartnerInit, Product, Transaction, TransactionInit,
};
use wayforpay_laravel::mms::MmsService;
use wayforpay_laravel::service::WayForPayService;
use wayforpay_laravel::{Error, SignatureGenerator};

/// `parseResponse` scenarios go through a PHP harness that passes `$returnKey`; no public method does, so they are
/// checked against the crate-private `parse_response` in `src/http.rs`.
const COVERED_ELSEWHERE: &[&str] = &["parseResponse"];

/// Fixtures whose input cannot be built through the typed Rust API; the type system makes this input
/// unrepresentable (see ADR 0011).
const UNREPRESENTABLE: &[&str] = &["settle_error_non_product.json"];

fn config(config: &Value) -> WayForPayConfig {
    WayForPayConfig {
        merchant_account: config["merchant_account"].as_str().unwrap().into(),
        secret_key: config["secret_key"].as_str().unwrap().into(),
        merchant_domain: config["merchant_domain"].as_str().unwrap().into(),
        timeout: std::time::Duration::from_secs(config["timeout"].as_u64().unwrap()).into(),
        default_hold_timeout: config["default_hold_timeout"].as_i64(),
        debug: config["debug"].as_bool().unwrap(),
    }
}

fn services(config: &Value) -> (WayForPayService, MmsService) {
    let config = self::config(config);
    let signature = Arc::new(SignatureGenerator::new(&config.secret_key));
    (
        WayForPayService::new(signature.clone(), &config),
        MmsService::new(signature, &config),
    )
}

fn products(specs: &[Value]) -> Result<Vec<Product>, Error> {
    specs
        .iter()
        .map(|spec| {
            Product::new(
                spec["name"].as_str().unwrap(),
                spec["price"].as_f64().unwrap(),
                spec["count"].as_i64().unwrap(),
            )
        })
        .collect()
}

fn account_transfer(spec: &Value) -> Result<AccountTransfer, Error> {
    let text = |key: &str| spec[key].as_str().map(str::to_string);
    AccountTransfer::new(AccountTransferInit {
        order_reference: text("orderReference").unwrap(),
        amount: spec["amount"].as_f64().unwrap(),
        currency: text("currency").unwrap(),
        iban: text("iban").unwrap(),
        okpo: text("okpo").unwrap(),
        account_name: text("accountName").unwrap(),
        description: text("description"),
        service_url: text("serviceUrl"),
        recipient_last_name: text("recipientLastName"),
        recipient_phone: text("recipientPhone"),
        recipient_email: text("recipientEmail"),
    })
}

fn card(spec: &Value) -> Result<Card, Error> {
    let text = |key: &str| spec[key].as_str().unwrap();
    Card::new(
        text("cardNumber"),
        text("expMonth"),
        text("expYear"),
        text("cvv"),
        spec["holderName"].as_str().map(str::to_string),
    )
}

fn compensation_card(spec: &Value) -> Result<CompensationCard, Error> {
    let text = |key: &str| spec[key].as_str().map(str::to_string);
    CompensationCard::new(CompensationCardInit {
        card_number: text("cardNumber").unwrap(),
        exp_month: text("expMonth"),
        exp_year: text("expYear"),
        cvv: text("cvv"),
        holder_name: text("holderName"),
    })
}

fn compensation_account(spec: &Value) -> Result<CompensationAccount, Error> {
    let text = |key: &str| spec[key].as_str().map(str::to_string);
    CompensationAccount::new(
        text("iban").unwrap(),
        text("okpo").unwrap(),
        text("name").unwrap(),
        text("mfo"),
    )
}

fn partner(spec: &Value) -> Result<Partner, Error> {
    let text = |key: &str| spec[key].as_str().map(str::to_string);
    Partner::new(PartnerInit {
        partner_code: text("partnerCode").unwrap(),
        site: text("site").unwrap(),
        phone: text("phone").unwrap(),
        email: text("email").unwrap(),
        description: text("description"),
        compensation_card: spec["compensationCard"]
            .as_object()
            .map(|_| compensation_card(&spec["compensationCard"]))
            .transpose()?,
        compensation_account: spec["compensationAccount"]
            .as_object()
            .map(|_| compensation_account(&spec["compensationAccount"]))
            .transpose()?,
        compensation_card_token: text("compensationCardToken"),
    })
}

fn merchant(spec: &Value) -> Result<Merchant, Error> {
    let text = |key: &str| spec[key].as_str().map(str::to_string);
    Merchant::new(MerchantInit {
        site: text("site").unwrap(),
        phone: text("phone").unwrap(),
        email: text("email").unwrap(),
        description: text("description"),
        compensation_card: spec["compensationCard"]
            .as_object()
            .map(|_| compensation_card(&spec["compensationCard"]))
            .transpose()?,
        compensation_account: spec["compensationAccount"]
            .as_object()
            .map(|_| compensation_account(&spec["compensationAccount"]))
            .transpose()?,
        compensation_card_token: text("compensationCardToken"),
    })
}

fn token(spec: &Value) -> Result<CardToken, Error> {
    CardToken::new(spec["recToken"].as_str().unwrap())
}

async fn call(service: &WayForPayService, mms: &MmsService, name: &str, args: &Value) -> Result<Value, Error> {
    let transaction = || common::transaction_from_fixture(&args["transaction"]);
    let text = |key: &str| args[key].as_str();
    match name {
        "createInvoice" => {
            let tx = transaction()?;
            service.create_invoice(&tx, text("returnUrl"), text("serviceUrl")).await
        }
        "removeInvoice" => service.remove_invoice(text("orderReference").unwrap()).await,
        "charge" => {
            let (tx, card) = (transaction()?, card(&args["card"])?);
            service.charge(&tx, &card, text("serviceUrl")).await
        }
        "holdCharge" => {
            let (tx, card) = (transaction()?, card(&args["card"])?);
            service.hold_charge(&tx, &card, text("serviceUrl")).await
        }
        "chargeWithToken" => {
            let (tx, token) = (transaction()?, token(&args["token"])?);
            service.charge_with_token(&tx, &token, text("serviceUrl")).await
        }
        "holdChargeWithToken" => {
            let (tx, token) = (transaction()?, token(&args["token"])?);
            service.hold_charge_with_token(&tx, &token, text("serviceUrl")).await
        }
        "checkStatus" => service.check_status(text("orderReference").unwrap()).await,
        "refund" => {
            service
                .refund(
                    text("orderReference").unwrap(),
                    args["amount"].as_f64().unwrap(),
                    text("currency").unwrap(),
                    text("comment").unwrap(),
                )
                .await
        }
        "cancelHold" => {
            service
                .cancel_hold(
                    text("orderReference").unwrap(),
                    args["amount"].as_f64().unwrap(),
                    text("currency").unwrap(),
                    // The PHP default comment is filled by the facade, so the service takes it explicitly.
                    text("comment").unwrap_or("Hold cancelled"),
                )
                .await
        }
        "p2pCredit" => {
            service
                .p2p_credit(
                    text("orderReference").unwrap(),
                    args["amount"].as_f64().unwrap(),
                    text("currency").unwrap(),
                    text("cardBeneficiary").unwrap(),
                    text("rec2Token"),
                )
                .await
        }
        "settle" => {
            let products = args["products"].as_array().map(|specs| products(specs)).transpose()?;
            service
                .settle(
                    text("orderReference").unwrap(),
                    args["amount"].as_f64().unwrap(),
                    text("currency").unwrap(),
                    products.as_deref(),
                )
                .await
        }
        "suspendRecurring" => service.suspend_recurring(text("orderReference").unwrap()).await,
        "resumeRecurring" => service.resume_recurring(text("orderReference").unwrap()).await,
        "removeRecurring" => service.remove_recurring(text("orderReference").unwrap()).await,
        "p2pAccount" => {
            let transfer = account_transfer(&args["transfer"])?;
            service.p2p_account(&transfer).await
        }
        "getCurrencyRates" => {
            let rates = service
                .get_currency_rates(args["orderDate"].as_i64().unwrap(), text("currency"))
                .await?;
            Ok(json!({"ratesDate": rates.rates_date(), "rates": rates.rates()}))
        }
        "verifyCard" => {
            #[expect(
                deprecated,
                reason = "the PHP fixture records the deprecated method's LogicException"
            )]
            let outcome = service.verify_card(text("orderReference").unwrap(), text("currency"));
            outcome.map(|never| match never {})
        }
        "addPartner" => mms.add_partner(&partner(&args["partner"])?).await,
        "partnerInfo" => mms.partner_info(text("partnerCode").unwrap()).await,
        "updatePartner" => {
            mms.update_partner(text("partnerCode").unwrap(), args["updates"].as_object().unwrap())
                .await
        }
        "addMerchant" => mms.add_merchant(&merchant(&args["merchant"])?).await,
        "merchantInfo" => {
            mms.merchant_info(text("merchantAccountInfo").unwrap(), text("secretKey").unwrap())
                .await
        }
        "merchantBalance" => mms.merchant_balance(text("toDate")).await,
        other => panic!("no dispatch for call {other}"),
    }
}

fn assert_error_matches(name: &str, err: &Error, expected: &Value) {
    let class = expected["class"].as_str().unwrap();
    let variant_matches = match class {
        "WayForPayException" => matches!(err, Error::WayForPay { .. }),
        "InvalidArgumentException" => matches!(err, Error::InvalidArgument(_)),
        "LogicException" => matches!(err, Error::Logic(_)),
        "TypeError" => matches!(err, Error::UnexpectedResponse(_)),
        "SignatureMismatchException" => matches!(err, Error::SignatureMismatch(_)),
        other => panic!("{name}: no Rust variant mapped for PHP class {other}"),
    };
    assert!(variant_matches, "{name}: expected {class}, got {err:?}");

    if class == "TypeError" {
        return;
    }
    assert_eq!(err.to_string(), expected["message"].as_str().unwrap(), "{name}");
    if class == "WayForPayException" {
        assert_eq!(
            err.reason_code().map(|code| json!(code as i64)).unwrap_or(Value::Null),
            expected["reason_code"],
            "{name}"
        );
        assert_eq!(err.response_data(), expected["response_data"], "{name}");
    }
}

#[laravel::test(app = common::create)]
async fn requests_match_php() {
    let mut checked = 0;
    let mut names = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/requests"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();

    for name in names {
        let fx = common::fixture(&format!("requests/{name}"));
        let call_name = fx["call"].as_str().unwrap();
        if COVERED_ELSEWHERE.contains(&call_name) || UNREPRESENTABLE.contains(&name.as_str()) {
            continue;
        }

        let http = client::fake()
            .with(
                "api.wayforpay.com/*",
                client::response()
                    .status(fx["fake_response"]["status"].as_u64().unwrap() as u16)
                    .body(fx["fake_response"]["body"].as_str().unwrap().to_string()),
            )
            .prevent_stray_requests();

        let (service, mms) = services(&fx["config"]);
        let outcome = call(&service, &mms, call_name, &fx["args"]).await;

        let sent = http.sent();
        let expected_sent = fx["sent"].as_array().unwrap();
        assert_eq!(sent.len(), expected_sent.len(), "{name}: request count");
        for (request, expected) in sent.iter().zip(expected_sent) {
            assert_eq!(
                std::str::from_utf8(request.body()).unwrap(),
                expected["body"].as_str().unwrap(),
                "{name}: body"
            );
            assert_eq!(request.url(), expected["url"].as_str().unwrap(), "{name}: url");
        }

        match (outcome, fx["error"].as_object()) {
            (Ok(result), None) => assert_eq!(
                serde_json::to_string(&result).unwrap(),
                serde_json::to_string(&fx["result"]).unwrap(),
                "{name}: result"
            ),
            (Err(err), Some(_)) => assert_error_matches(&name, &err, &fx["error"]),
            (outcome, expected) => panic!("{name}: got {outcome:?}, fixture error {expected:?}"),
        }
        drop(http);
        checked += 1;
    }

    assert_eq!(checked, 87, "request fixtures checked");
}

fn transaction_with_client() -> Transaction {
    let client = Client::new(ClientInit {
        email: Some("john@example.com".into()),
        ..Default::default()
    })
    .unwrap();
    let mut transaction = Transaction::new(TransactionInit {
        order_reference: "ORD_IP".into(),
        amount: 100.0,
        currency: "UAH".into(),
        order_date: 1415379863,
        client: Some(client),
        ..Default::default()
    })
    .unwrap();
    transaction.add_product(Product::new("Item", 100.0, 1).unwrap());
    transaction
}

fn approved() -> HttpFake {
    client::fake()
        .with(
            "api.wayforpay.com/*",
            client::response().json(json!({"transactionStatus": "Approved", "reasonCode": 1100})),
        )
        .prevent_stray_requests()
}

fn sent_body(http: &HttpFake) -> String {
    let sent = http.sent();
    assert_eq!(sent.len(), 1);
    String::from_utf8(sent[0].body().to_vec()).unwrap()
}

fn card_for_ip_tests() -> Card {
    Card::new("4111111111111111", "12", "29", "123", None).unwrap()
}

fn app_with_charge_route() -> Application {
    async fn charge(service: Inject<WayForPayService>) -> laravel::Result<String> {
        let response = service
            .charge(&transaction_with_client(), &card_for_ip_tests(), None)
            .await?;
        Ok(response.to_string())
    }

    common::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/charge", charge);
            });
        })
        .create()
}

#[laravel::test(app = common::create)]
async fn charge_outside_request_uses_localhost_ip(app: Application) {
    let body = app
        .scope(async || {
            let http = approved();
            let service = laravel::resolve::<WayForPayService>().await.unwrap();
            service
                .charge(&transaction_with_client(), &card_for_ip_tests(), None)
                .await
                .unwrap();
            sent_body(&http)
        })
        .await;

    assert!(body.contains(r#""clientIpAddress":"127.0.0.1""#), "{body}");
}

#[laravel::test(app = app_with_charge_route)]
async fn charge_inside_request_uses_request_ip(app: Application) {
    let http = approved();

    app.get("/charge").with_ip([203, 0, 113, 7]).await.assert_ok();

    let body = sent_body(&http);
    assert!(body.contains(r#""clientIpAddress":"203.0.113.7""#), "{body}");
}

#[laravel::test(app = common::create)]
async fn falsy_service_url_is_omitted_like_php(app: Application) {
    let service = app.resolve::<WayForPayService>().await;
    for url in ["", "0"] {
        let http = approved();
        service
            .charge(&transaction_with_client(), &card_for_ip_tests(), Some(url))
            .await
            .unwrap();
        service
            .create_invoice(&transaction_with_client(), None, Some(url))
            .await
            .unwrap();
        for request in http.sent() {
            let body: Value = serde_json::from_slice(request.body()).unwrap();
            assert!(body.get("serviceUrl").is_none(), "{url:?}");
        }
    }
}
