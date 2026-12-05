mod common;

use std::sync::Arc;

use serde_json::Value;
use wayforpay_laravel::config::WayForPayConfig;
use wayforpay_laravel::service::WayForPayService;
use wayforpay_laravel::{Error, SignatureGenerator};

fn service_from(config: &Value) -> WayForPayService {
    let config = WayForPayConfig {
        merchant_account: config["merchant_account"].as_str().unwrap().into(),
        secret_key: config["secret_key"].as_str().unwrap().into(),
        merchant_domain: config["merchant_domain"].as_str().unwrap().into(),
        timeout: std::time::Duration::from_secs(config["timeout"].as_u64().unwrap()).into(),
        default_hold_timeout: config["default_hold_timeout"].as_i64(),
        debug: config["debug"].as_bool().unwrap(),
    };
    WayForPayService::new(Arc::new(SignatureGenerator::new(&config.secret_key)), &config)
}

struct Outcome {
    html: Result<String, Error>,
    form_data: Result<Value, Error>,
}

fn dispatch(service: &WayForPayService, fixture: &Value) -> Outcome {
    let args = &fixture["args"];
    let return_url = args["returnUrl"].as_str();
    let service_url = args["serviceUrl"].as_str();
    let call = fixture["call"].as_str().unwrap();
    let data_call = fixture["data_call"].as_str().unwrap();

    match call {
        "purchase" | "hold" => {
            assert_eq!(
                data_call,
                if call == "purchase" {
                    "getPurchaseFormData"
                } else {
                    "getHoldFormData"
                }
            );
            let build = common::transaction_from_fixture(&args["transaction"]);
            let run = |render: bool| {
                let transaction = build.as_ref().map_err(|e| Error::InvalidArgument(e.to_string()))?;
                match (call, render) {
                    ("purchase", true) => service
                        .purchase(transaction, return_url, service_url)
                        .map(Value::String),
                    ("purchase", false) => service.get_purchase_form_data(transaction, return_url, service_url),
                    (_, true) => service.hold(transaction, return_url, service_url).map(Value::String),
                    (_, false) => service.get_hold_form_data(transaction, return_url, service_url),
                }
            };
            Outcome {
                html: run(true).map(|v| v.as_str().unwrap().to_string()),
                form_data: run(false),
            }
        }
        "verify" => {
            assert_eq!(data_call, "getVerifyFormData");
            let order_reference = args["orderReference"].as_str().unwrap();
            let return_url = args["returnUrl"].as_str().unwrap();
            let currency = args["currency"].as_str();
            Outcome {
                html: service.verify(order_reference, return_url, service_url, currency),
                form_data: service.get_verify_form_data(order_reference, return_url, service_url, currency),
            }
        }
        other => panic!("unknown form call {other:?}"),
    }
}

fn keys(value: &Value) -> Vec<&String> {
    value.as_object().unwrap().keys().collect()
}

fn assert_php_error(error: &Error, expected: &Value, name: &str) {
    let class = expected["class"].as_str().unwrap();
    let matches_class = match class {
        "InvalidArgumentException" => matches!(error, Error::InvalidArgument(_)),
        "LogicException" => matches!(error, Error::Logic(_)),
        other => panic!("{name}: unmapped PHP exception class {other}"),
    };
    assert!(matches_class, "{name}: expected {class}, got {error:?}");
    assert_eq!(error.to_string(), expected["message"].as_str().unwrap(), "{name}");
}

#[test]
fn forms_match_php() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/forms");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    assert!(names.len() >= 21, "forms fixtures went missing: {names:?}");

    for file in names {
        let name = format!("forms/{file}");
        let fixture = common::fixture(&name);
        let outcome = dispatch(&service_from(&fixture["config"]), &fixture);

        if fixture["error"].is_null() {
            assert_eq!(outcome.html.unwrap(), fixture["html"].as_str().unwrap(), "{name}: html");
            let form_data = outcome.form_data.unwrap();
            assert_eq!(keys(&form_data), keys(&fixture["form_data"]), "{name}: key order");
            assert_eq!(form_data, fixture["form_data"], "{name}: form_data");
        } else {
            assert!(fixture["html"].is_null() && fixture["form_data"].is_null(), "{name}");
            assert_php_error(&outcome.html.unwrap_err(), &fixture["error"], &name);
            assert_php_error(&outcome.form_data.unwrap_err(), &fixture["error"], &name);
        }
    }
}

#[test]
fn form_escapes_cyrillic_and_quotes() {
    let fixture = common::fixture("forms/purchase_escapes_cyrillic_and_quotes.json");
    assert_eq!(
        fixture["args"]["transaction"]["products"][0]["name"],
        "Чай \"O'Neil\" <1>"
    );

    let outcome = dispatch(&service_from(&fixture["config"]), &fixture);
    let html = outcome.html.unwrap();

    assert_eq!(html, fixture["html"].as_str().unwrap());
    assert!(html.contains(r#"name="productName[]" value="Чай &quot;O&#039;Neil&quot; &lt;1&gt;" />"#));
    assert_eq!(
        outcome.form_data.unwrap()["productName"][0],
        "Чай \"O'Neil\" <1>",
        "form data keeps the raw value"
    );
}
