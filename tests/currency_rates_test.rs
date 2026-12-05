mod common;

use laravel::http::client::{self, HttpFake};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use wayforpay_laravel::Error;
use wayforpay_laravel::enums::ReasonCode;
use wayforpay_laravel::service::WayForPayService;

const SECRET_KEY: &str = "flk3409refn54t54t*FNJRET";

fn fake_currency_rates_response() -> Value {
    json!({
        "REASONCODE": 1100,
        "REASON": "OK",
        "RATESDATE": 1519115604,
        "RATES": {
            "AUD": 19.41,
            "BTC": 192278,
            "CAD": 19.44,
            "CHF": 27.08,
            "CNY": 3.85,
            "CZK": 1.11,
            "EUR": 29.76,
            "GBP": 33.78,
            "HKD": 3.37,
            "ILS": 7.39,
            "JPY": 0.23,
            "KZT": 0.08,
            "PLN": 7.04,
            "SGD": 18.98,
            "USD": 26.45,
        },
    })
}

fn fake(response: Value) -> HttpFake {
    client::fake()
        .with("api.wayforpay.com/api", client::response().json(response))
        .prevent_stray_requests()
}

fn fake_raw(status: u16, body: &str) -> HttpFake {
    client::fake()
        .with(
            "api.wayforpay.com/api",
            client::response().status(status).body(body.to_string()),
        )
        .prevent_stray_requests()
}

fn body(request: &client::Request) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn expected_signature() -> String {
    wayforpay_laravel::SignatureGenerator::new(SECRET_KEY).generate(&[json!("test_merch_n1"), json!(1519885604)])
}

fn wayforpay(err: Error) -> (String, Option<ReasonCode>, Value) {
    match err {
        Error::WayForPay {
            message,
            reason_code,
            response_data,
            ..
        } => (message, reason_code, response_data),
        other => panic!("expected Error::WayForPay, got {other:?}"),
    }
}

fn previous_of(err: &Error) -> &Error {
    std::error::Error::source(err)
        .and_then(|source| source.downcast_ref::<Error>())
        .expect("the error carries an Error as its cause, like PHP's getPrevious()")
}

async fn failure_of(app: &Application, response: Value) -> (String, Option<ReasonCode>, Value) {
    let _http = fake(response);
    let service = app.resolve::<WayForPayService>().await;
    wayforpay(service.get_currency_rates(1519885604, None).await.unwrap_err())
}

#[laravel::test(app = common::create)]
async fn ac_1_sends_correct_request_payload(app: Application) {
    let http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    service.get_currency_rates(1519885604, None).await.unwrap();

    http.assert_sent(|request| {
        let data = body(request);
        request.url() == "https://api.wayforpay.com/api"
            && data["transactionType"] == "CURRENCY_RATES"
            && data["merchantAccount"] == "test_merch_n1"
            && data["orderDate"] == 1519885604
            && data["apiVersion"] == 1
    });
}

#[laravel::test(app = common::create)]
async fn ac_2_signs_request_with_the_correct_signature(app: Application) {
    let http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    service.get_currency_rates(1519885604, None).await.unwrap();

    let expected = expected_signature();
    http.assert_sent(|request| body(request)["merchantSignature"] == expected.as_str());
}

#[laravel::test(app = common::create)]
async fn ac_3_signature_is_unaffected_by_currency_filter(app: Application) {
    let http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    service.get_currency_rates(1519885604, Some("USD")).await.unwrap();

    let expected = expected_signature();
    http.assert_sent(|request| body(request)["merchantSignature"] == expected.as_str());
}

#[laravel::test(app = common::create)]
async fn ac_4_currency_key_omitted_when_not_provided(app: Application) {
    let http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    service.get_currency_rates(1519885604, None).await.unwrap();

    http.assert_sent(|request| body(request).get("currency").is_none());
}

#[laravel::test(app = common::create)]
async fn ac_4_currency_is_sent_uppercased(app: Application) {
    let http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    service.get_currency_rates(1519885604, Some("CHF")).await.unwrap();
    http.assert_sent(|request| body(request)["currency"] == "CHF");

    service.get_currency_rates(1519885604, Some("usd")).await.unwrap();
    http.assert_sent(|request| body(request)["currency"] == "USD");
}

#[laravel::test(app = common::create)]
async fn ac_5_returns_all_rates_as_floats(app: Application) {
    let _http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, None).await.unwrap();

    assert_eq!(rates.rates().len(), 15);
    assert_eq!(rates.rates()["EUR"], json!(29.76));
    assert_eq!(rates.rates()["BTC"], json!(192278.0));
    assert!(rates.rates()["BTC"].is_f64());
    assert!(rates.rates().values().all(Value::is_f64));
}

#[laravel::test(app = common::create)]
async fn ac_6_rates_date_comes_from_ratesdate_not_order_date(app: Application) {
    let _http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, None).await.unwrap();

    assert_eq!(rates.rates_date(), 1519115604);
    assert_ne!(rates.rates_date(), 1519885604);
}

#[laravel::test(app = common::create)]
async fn currency_filter_returns_exactly_the_requested_currency(app: Application) {
    let _http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, Some("USD")).await.unwrap();

    assert_eq!(Value::Object(rates.rates().clone()), json!({"USD": 26.45}));
}

#[laravel::test(app = common::create)]
async fn currency_filter_returns_empty_map_when_currency_is_absent_from_rates(app: Application) {
    let _http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, Some("ZZZ")).await.unwrap();

    assert!(rates.rates().is_empty());
}

#[laravel::test(app = common::create)]
async fn missing_rates_returns_empty_map(app: Application) {
    let _http = fake(json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604}));
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, None).await.unwrap();

    assert!(rates.rates().is_empty());
}

#[laravel::test(app = common::create)]
async fn null_rates_returns_empty_map(app: Application) {
    let _http = fake(json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604, "RATES": null}));
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, None).await.unwrap();

    assert!(rates.rates().is_empty());
}

#[laravel::test(app = common::create)]
async fn empty_object_rates_returns_empty_map(app: Application) {
    let _http = fake(json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604, "RATES": []}));
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, None).await.unwrap();

    assert!(rates.rates().is_empty());
}

#[laravel::test(app = common::create)]
async fn rates_as_a_non_array_value_throws_way_for_pay_exception(app: Application) {
    let (message, ..) = failure_of(
        &app,
        json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604, "RATES": "oops"}),
    )
    .await;

    assert_eq!(message, "Invalid RATES in currency rates response");
}

#[laravel::test(app = common::create)]
async fn a_non_numeric_rate_value_throws_way_for_pay_exception(app: Application) {
    let (message, ..) = failure_of(
        &app,
        json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604, "RATES": {"USD": "26.45"}}),
    )
    .await;

    assert_eq!(message, "Invalid RATES in currency rates response");
}

#[laravel::test(app = common::create)]
async fn a_malformed_currency_code_that_survives_normalization_is_rethrown_as_way_for_pay_exception(app: Application) {
    let _http = fake(json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604, "RATES": {"US": 1.0}}));
    let service = app.resolve::<WayForPayService>().await;
    let err = service.get_currency_rates(1519885604, None).await.unwrap_err();

    match previous_of(&err) {
        Error::InvalidArgument(message) => {
            assert_eq!(message, "Currency rate key must be a 3-letter uppercase code")
        }
        other => panic!("expected Error::InvalidArgument as the cause, got {other:?}"),
    }
    let (message, reason_code, response_data) = wayforpay(err);

    assert_eq!(message, "Malformed currency rates response");
    assert_eq!(reason_code, None);
    assert_eq!(
        response_data,
        json!({"REASONCODE": 1100, "REASON": "OK", "RATESDATE": 1519115604, "RATES": {"US": 1.0}})
    );
}

#[laravel::test(app = common::create)]
async fn missing_ratesdate_throws_way_for_pay_exception(app: Application) {
    let (message, ..) = failure_of(
        &app,
        json!({"REASONCODE": 1100, "REASON": "OK", "RATES": {"USD": 26.45}}),
    )
    .await;

    assert_eq!(message, "Missing or invalid RATESDATE in currency rates response");
}

#[laravel::test(app = common::create)]
async fn ac_7_uppercase_reasoncode_1109_maps_to_format_error(app: Application) {
    let (message, reason_code, response_data) =
        failure_of(&app, json!({"REASONCODE": 1109, "REASON": "Format error"})).await;

    assert_eq!(reason_code, Some(ReasonCode::FormatError));
    assert_eq!(message, "Format error");
    assert_eq!(response_data, json!({"REASONCODE": 1109, "REASON": "Format error"}));
}

#[laravel::test(app = common::create)]
async fn ac_7_uppercase_reasoncode_1124_maps_to_signature_mismatch(app: Application) {
    let (message, reason_code, _) = failure_of(&app, json!({"REASONCODE": 1124, "REASON": "Signature is wrong"})).await;

    assert_eq!(reason_code, Some(ReasonCode::SignatureMismatch));
    assert_eq!(message, "Signature is wrong");
}

#[laravel::test(app = common::create)]
async fn ac_8_unknown_reasoncode_throws_way_for_pay_exception_with_null_reason_code(app: Application) {
    let (_, reason_code, _) = failure_of(&app, json!({"REASONCODE": 9999, "REASON": "Unknown failure"})).await;

    assert_eq!(reason_code, None);
}

#[laravel::test(app = common::create)]
async fn camel_case_reason_code_1124_is_also_treated_as_a_failure(app: Application) {
    let _http = fake(json!({"reasonCode": 1124, "reason": "Signature is wrong"}));
    let service = app.resolve::<WayForPayService>().await;

    let err = service.get_currency_rates(1519885604, None).await.unwrap_err();

    assert!(matches!(err, Error::WayForPay { .. }));
}

#[laravel::test(app = common::create)]
async fn response_without_any_reason_code_throws_way_for_pay_exception(app: Application) {
    let (message, ..) = failure_of(&app, json!({"RATESDATE": 1519115604, "RATES": {"USD": 26.45}})).await;

    assert_eq!(message, "Currency rates request failed");
}

async fn assert_fallback_message_for_reason(app: &Application, reason: Value) {
    let (message, reason_code, _) = failure_of(app, json!({"REASONCODE": 1109, "REASON": reason})).await;

    assert_eq!(message, "Currency rates request failed");
    assert_eq!(reason_code, Some(ReasonCode::FormatError));
}

#[laravel::test(app = common::create)]
async fn non_string_reason_on_error_response_throws_way_for_pay_exception_with_fallback_message_integer(
    app: Application,
) {
    assert_fallback_message_for_reason(&app, json!(12345)).await;
}

#[laravel::test(app = common::create)]
async fn non_string_reason_on_error_response_throws_way_for_pay_exception_with_fallback_message_array(
    app: Application,
) {
    assert_fallback_message_for_reason(&app, json!([])).await;
}

#[laravel::test(app = common::create)]
async fn non_string_reason_on_error_response_throws_way_for_pay_exception_with_fallback_message_boolean(
    app: Application,
) {
    assert_fallback_message_for_reason(&app, json!(false)).await;
}

#[laravel::test(app = common::create)]
async fn non_string_reason_on_error_response_throws_way_for_pay_exception_with_fallback_message_empty_string(
    app: Application,
) {
    assert_fallback_message_for_reason(&app, json!("")).await;
}

#[laravel::test(app = common::create)]
async fn ac_9_http_500_throws_way_for_pay_exception_with_status_in_response_data(app: Application) {
    let _http = fake_raw(500, "Internal Server Error");
    let service = app.resolve::<WayForPayService>().await;

    let (message, _, response_data) = wayforpay(service.get_currency_rates(1519885604, None).await.unwrap_err());

    assert_eq!(message, "API request failed");
    assert_eq!(response_data["status"], 500);
}

#[laravel::test(app = common::create)]
async fn non_json_200_response_throws_way_for_pay_exception_not_type_error(app: Application) {
    let _http = fake_raw(200, "<html>Not JSON</html>");
    let service = app.resolve::<WayForPayService>().await;

    let (message, ..) = wayforpay(service.get_currency_rates(1519885604, None).await.unwrap_err());

    assert_eq!(message, "Malformed currency rates response");
}

#[laravel::test(app = common::create)]
async fn infinite_rate_value_in_raw_response_throws_way_for_pay_exception(app: Application) {
    let _http = fake_raw(
        200,
        r#"{"REASONCODE":1100,"RATESDATE":1519115604,"RATES":{"USD":1e400}}"#,
    );
    let service = app.resolve::<WayForPayService>().await;

    let err = service.get_currency_rates(1519885604, None).await.unwrap_err();

    match previous_of(&err) {
        Error::InvalidArgument(message) => {
            assert_eq!(message, "Currency rate value must be a finite non-negative float")
        }
        other => panic!("expected Error::InvalidArgument as the cause, got {other:?}"),
    }
    let (message, ..) = wayforpay(err);

    assert_eq!(message, "Malformed currency rates response");
}

#[laravel::test(app = common::create)]
async fn ac_10_order_date_zero_throws_invalid_argument_exception_and_sends_nothing(app: Application) {
    let http = client::fake().prevent_stray_requests();
    let service = app.resolve::<WayForPayService>().await;

    let err = service.get_currency_rates(0, None).await.unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert_eq!(err.to_string(), "orderDate must be a positive unix timestamp");
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn ac_10_negative_order_date_throws_invalid_argument_exception_and_sends_nothing(app: Application) {
    let http = client::fake().prevent_stray_requests();
    let service = app.resolve::<WayForPayService>().await;

    let err = service.get_currency_rates(-1, None).await.unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert_eq!(err.to_string(), "orderDate must be a positive unix timestamp");
    http.assert_nothing_sent();
}

async fn assert_invalid_currency_code(app: &Application, currency: &str) {
    let http = client::fake().prevent_stray_requests();
    let service = app.resolve::<WayForPayService>().await;

    let err = service
        .get_currency_rates(1519885604, Some(currency))
        .await
        .unwrap_err();

    assert!(matches!(err, Error::InvalidArgument(_)));
    assert_eq!(err.to_string(), "Currency must be a 3-letter code");
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn ac_11_invalid_currency_codes_throw_invalid_argument_exception_and_send_nothing_empty(app: Application) {
    assert_invalid_currency_code(&app, "").await;
}

#[laravel::test(app = common::create)]
async fn ac_11_invalid_currency_codes_throw_invalid_argument_exception_and_send_nothing_us(app: Application) {
    assert_invalid_currency_code(&app, "us").await;
}

#[laravel::test(app = common::create)]
async fn ac_11_invalid_currency_codes_throw_invalid_argument_exception_and_send_nothing_us_d(app: Application) {
    assert_invalid_currency_code(&app, "US D").await;
}

#[laravel::test(app = common::create)]
async fn ac_11_invalid_currency_codes_throw_invalid_argument_exception_and_send_nothing_usdt(app: Application) {
    assert_invalid_currency_code(&app, "USDT").await;
}

#[laravel::test(app = common::create)]
async fn ac_11_invalid_currency_codes_throw_invalid_argument_exception_and_send_nothing_trailing_newline(
    app: Application,
) {
    assert_invalid_currency_code(&app, "USD\n").await;
}

async fn assert_valid_currency_code(app: &Application, currency: &str) {
    let http = fake(fake_currency_rates_response());
    let service = app.resolve::<WayForPayService>().await;

    service.get_currency_rates(1519885604, Some(currency)).await.unwrap();

    let expected = currency.to_ascii_uppercase();
    http.assert_sent(|request| body(request)["currency"] == expected.as_str());
}

#[laravel::test(app = common::create)]
async fn ac_11_valid_3_letter_currency_codes_are_accepted_btc(app: Application) {
    assert_valid_currency_code(&app, "BTC").await;
}

#[laravel::test(app = common::create)]
async fn ac_11_valid_3_letter_currency_codes_are_accepted_chf(app: Application) {
    assert_valid_currency_code(&app, "CHF").await;
}

// Cases beyond the PHP suite, recorded by the parity fixtures and PHP casts.

#[laravel::test(app = common::create)]
async fn ratesdate_accepts_numeric_strings_and_casts_them_like_php(app: Application) {
    for (raw, expected) in [
        (json!("1700000000"), 1700000000),
        (json!(" 1700000000 "), 1700000000),
        (json!("1.7e9"), 1700000000),
        (json!(1700000000.9), 1700000000),
    ] {
        let _http = fake(json!({"REASONCODE": 1100, "RATESDATE": raw, "RATES": {}}));
        let service = app.resolve::<WayForPayService>().await;

        let rates = service.get_currency_rates(1519885604, None).await.unwrap();

        assert_eq!(rates.rates_date(), expected, "{raw}");
    }
}

#[laravel::test(app = common::create)]
async fn ratesdate_that_is_not_numeric_is_rejected(app: Application) {
    for raw in [
        json!("yesterday"),
        json!("0x1A"),
        json!("1700000000abc"),
        json!(true),
        json!([1]),
    ] {
        let (message, reason_code, _) = failure_of(&app, json!({"REASONCODE": 1100, "RATESDATE": raw})).await;

        assert_eq!(
            message, "Missing or invalid RATESDATE in currency rates response",
            "{raw}"
        );
        assert_eq!(reason_code, Some(ReasonCode::Ok), "{raw}");
    }
}

#[laravel::test(app = common::create)]
async fn lowercase_rate_keys_are_uppercased_and_reason_code_strings_are_cast(app: Application) {
    let _http = fake(json!({
        "reasonCode": "1100", "reason": "Ok", "RATESDATE": "1700000000", "RATES": {"usd": 41, "eur": 44.75}
    }));
    let service = app.resolve::<WayForPayService>().await;

    let rates = service.get_currency_rates(1519885604, None).await.unwrap();

    assert_eq!(rates.rates_date(), 1700000000);
    assert_eq!(
        serde_json::to_string(rates.rates()).unwrap(),
        r#"{"USD":41.0,"EUR":44.75}"#
    );
}
