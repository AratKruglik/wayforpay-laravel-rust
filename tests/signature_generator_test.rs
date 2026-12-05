mod common;

use serde_json::{Map, Value, json};
use wayforpay_laravel::signature::SignatureGenerator;

const KEY: &str = "flk3409refn54t54t*FNJRET";

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        Value::Array(items) if items.is_empty() => Map::new(),
        other => panic!("expected a JSON object, got {other}"),
    }
}

fn hmac_md5_reference(message: &str) -> String {
    SignatureGenerator::new(KEY).generate(&[json!(message)])
}

#[test]
fn signatures_match_php_fixtures() {
    let rows = common::fixture("signatures.json");
    let rows = rows.as_array().expect("signatures.json is an array");
    assert!(!rows.is_empty());
    let generator = SignatureGenerator::new(KEY);

    for row in rows {
        let method = row["method"].as_str().expect("method");
        let data = &row["data"];
        let expected = row["expected"].as_str().expect("expected");
        let actual = match method {
            "generate" => generator.generate(data.as_array().expect("generate takes a list")),
            "generateResponseSignature" => generator.generate_response_signature(
                data["orderReference"].as_str().expect("orderReference"),
                data["status"].as_str().expect("status"),
                data["time"].as_i64().expect("time"),
            ),
            "generateForPurchase" => generator.generate_for_purchase(&object(data.clone())),
            "generateForRefund" => generator.generate_for_refund(&object(data.clone())),
            "generateForCheckStatus" => generator.generate_for_check_status(&object(data.clone())),
            "generateForCurrencyRates" => generator.generate_for_currency_rates(&object(data.clone())),
            "generateForRemoveInvoice" => generator.generate_for_remove_invoice(&object(data.clone())),
            "generateForP2PCredit" => generator.generate_for_p2p_credit(&object(data.clone())),
            "generateForSettle" => generator.generate_for_settle(&object(data.clone())),
            "generateForVerify" => generator.generate_for_verify(&object(data.clone())),
            "generateForCharge" => generator.generate_for_charge(&object(data.clone())),
            "generateForServiceUrl" => generator.generate_for_service_url(&object(data.clone())),
            "generateForAddPartner" => generator.generate_for_add_partner(&object(data.clone())),
            "generateForPartnerInfo" => generator.generate_for_partner_info(&object(data.clone())),
            "generateForUpdatePartner" => generator.generate_for_update_partner(&object(data.clone())),
            "generateForAddMerchant" => generator.generate_for_add_merchant(&object(data.clone())),
            "generateForMerchantBalance" => generator.generate_for_merchant_balance(&object(data.clone())),
            "generateForP2pAccount" => generator.generate_for_p2p_account(&object(data.clone())),
            other => panic!("signatures.json has a row for an unknown method: {other}"),
        };
        assert_eq!(actual, expected, "{method} with {data}");
    }
}

#[test]
fn purchase_signature_with_float_amount_matches_php() {
    let rows = common::fixture("signatures.json");
    let float_amount = json!(0.1 + 0.2);
    let row = rows
        .as_array()
        .expect("array")
        .iter()
        .find(|row| row["method"] == "generateForPurchase" && row["data"]["amount"] == float_amount)
        .expect("fixture row with amount 0.1 + 0.2");

    let signature = SignatureGenerator::new(KEY).generate_for_purchase(&object(row["data"].clone()));

    assert_eq!(signature, row["expected"].as_str().expect("expected"));
}

#[test]
fn it_generates_correct_signature_for_purchase() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "merchantDomainName": "www.market.ua",
        "orderReference": "DH783023",
        "orderDate": 1415379863,
        "amount": 1547.36,
        "currency": "UAH",
        "productName": [
            "Процесор Intel Core i5-4670 3.4GHz",
            "Пам'ять Kingston DDR3-1600 4096MB PC3-12800"
        ],
        "productCount": [1, 1],
        "productPrice": [1000, 547.36]
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_purchase(&data);

    assert_eq!(signature, "ee828f71ed93441c07eb3eef67762a5c");
}

#[test]
fn it_generates_correct_signature_for_add_partner() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "partnerCode": "partner_001",
        "phone": "+380501234567",
        "email": "partner@example.com",
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_add_partner(&data);

    assert_eq!(
        signature,
        hmac_md5_reference("test_merch_n1;partner_001;+380501234567;partner@example.com")
    );
}

#[test]
fn it_generates_correct_signature_for_partner_info() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "partnerCode": "partner_001",
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_partner_info(&data);

    assert_eq!(signature, hmac_md5_reference("test_merch_n1;partner_001"));
}

#[test]
fn it_generates_correct_signature_for_update_partner() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "partnerCode": "partner_001",
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_update_partner(&data);

    assert_eq!(signature, hmac_md5_reference("test_merch_n1;partner_001"));
}

#[test]
fn it_generates_correct_signature_for_add_merchant() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "site": "https://shop.com",
        "phone": "+380501234567",
        "email": "shop@example.com",
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_add_merchant(&data);

    assert_eq!(
        signature,
        hmac_md5_reference("test_merch_n1;https://shop.com;+380501234567;shop@example.com")
    );
}

#[test]
fn it_generates_correct_signature_for_merchant_balance() {
    let data = object(json!({"merchantAccount": "test_merch_n1"}));

    let signature = SignatureGenerator::new(KEY).generate_for_merchant_balance(&data);

    assert_eq!(signature, hmac_md5_reference("test_merch_n1"));
}

#[test]
fn generate_for_purchase_signature_is_byte_identical_with_and_without_merchant_transaction_type_and_hold_timeout() {
    let generator = SignatureGenerator::new(KEY);
    let base_data = object(json!({
        "merchantAccount": "test_merch_n1",
        "merchantDomainName": "www.market.ua",
        "orderReference": "ORD_HOLD_001",
        "orderDate": 1415379863,
        "amount": 100.0,
        "currency": "UAH",
        "productName": ["Item"],
        "productCount": [1],
        "productPrice": [100.0],
    }));
    let mut hold_data = base_data.clone();
    hold_data.insert("merchantTransactionType".into(), json!("AUTH"));
    hold_data.insert("holdTimeout".into(), json!(604800));

    assert_eq!(
        generator.generate_for_purchase(&hold_data),
        generator.generate_for_purchase(&base_data)
    );
}

#[test]
fn generate_for_charge_signature_is_byte_identical_with_and_without_merchant_transaction_type_and_hold_timeout() {
    let generator = SignatureGenerator::new(KEY);
    let base_data = object(json!({
        "merchantAccount": "test_merch_n1",
        "merchantDomainName": "www.market.ua",
        "orderReference": "ORD_HOLD_002",
        "orderDate": 1415379863,
        "amount": 100.0,
        "currency": "UAH",
        "card": "4111111111111111",
        "expMonth": "12",
        "expYear": "25",
        "cardCvv": "123",
        "cardHolder": "John Doe",
        "productName": ["Item"],
        "productCount": [1],
        "productPrice": [100.0],
    }));
    let mut hold_data = base_data.clone();
    hold_data.insert("merchantTransactionType".into(), json!("AUTH"));
    hold_data.insert("holdTimeout".into(), json!(604800));

    assert_eq!(
        generator.generate_for_charge(&hold_data),
        generator.generate_for_charge(&base_data)
    );
}

#[test]
fn generate_for_charge_for_token_payload_without_card_key_matches_9_value_formula() {
    let generator = SignatureGenerator::new(KEY);
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "merchantDomainName": "www.market.ua",
        "orderReference": "ORD_TOKEN_001",
        "orderDate": 1415379863,
        "amount": 100.0,
        "currency": "UAH",
        "recToken": "tok_abc123",
        "productName": ["Item"],
        "productCount": [1],
        "productPrice": [100.0],
    }));

    let signature = generator.generate_for_charge(&data);

    let expected = generator.generate(&[
        json!("test_merch_n1"),
        json!("www.market.ua"),
        json!("ORD_TOKEN_001"),
        json!(1415379863),
        json!(100.0),
        json!("UAH"),
        json!("Item"),
        json!("1"),
        json!("100"),
    ]);
    assert_eq!(signature, expected);
}

#[test]
fn generate_for_charge_signature_is_unaffected_by_presence_of_rec_token() {
    let generator = SignatureGenerator::new(KEY);
    let base_data = object(json!({
        "merchantAccount": "test_merch_n1",
        "merchantDomainName": "www.market.ua",
        "orderReference": "ORD_TOKEN_002",
        "orderDate": 1415379863,
        "amount": 100.0,
        "currency": "UAH",
        "productName": ["Item"],
        "productCount": [1],
        "productPrice": [100.0],
    }));
    let mut token_data = base_data.clone();
    token_data.insert("recToken".into(), json!("tok_xyz789"));

    assert_eq!(
        generator.generate_for_charge(&token_data),
        generator.generate_for_charge(&base_data)
    );
}

#[test]
fn generate_for_charge_card_based_signature_differs_from_token_based_signature_with_equivalent_non_card_fields() {
    let generator = SignatureGenerator::new(KEY);
    let shared_fields = object(json!({
        "merchantAccount": "test_merch_n1",
        "merchantDomainName": "www.market.ua",
        "orderReference": "ORD_TOKEN_003",
        "orderDate": 1415379863,
        "amount": 100.0,
        "currency": "UAH",
        "productName": ["Item"],
        "productCount": [1],
        "productPrice": [100.0],
    }));
    let mut card_data = shared_fields.clone();
    card_data.extend(object(json!({
        "card": "4111111111111111",
        "expMonth": "12",
        "expYear": "25",
        "cardCvv": "123",
        "cardHolder": "John Doe",
    })));
    let mut token_data = shared_fields;
    token_data.insert("recToken".into(), json!("tok_abc123"));

    assert_ne!(
        generator.generate_for_charge(&card_data),
        generator.generate_for_charge(&token_data)
    );
}

#[test]
fn it_generates_correct_signature_for_settle_with_explicit_expected_value() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD_AUTH",
        "amount": 60.0,
        "currency": "UAH",
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_settle(&data);

    assert_eq!(signature, hmac_md5_reference("test_merch_n1;ORD_AUTH;60;UAH"));
}

#[test]
fn generate_for_settle_signature_is_unaffected_by_mixed_in_product_fields() {
    let generator = SignatureGenerator::new(KEY);
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD_AUTH",
        "amount": 60.0,
        "currency": "UAH",
    }));
    let mut data_with_products = data.clone();
    data_with_products.extend(object(json!({
        "productName": ["Item"],
        "productPrice": [60.0],
        "productCount": [1],
    })));

    assert_eq!(
        generator.generate_for_settle(&data_with_products),
        generator.generate_for_settle(&data)
    );
}

#[test]
fn it_generates_correct_signature_for_p2p_account() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "orderReference": "ORD_P2P_001",
        "amount": 1500.00,
        "currency": "UAH",
        "iban": "UA213223130000026007233566001",
        "okpo": "12345678",
        "accountName": "Test Receiver",
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_p2p_account(&data);

    assert_eq!(
        signature,
        hmac_md5_reference("test_merch_n1;ORD_P2P_001;1500;UAH;UA213223130000026007233566001;12345678;Test Receiver")
    );
}

#[test]
fn it_generates_correct_signature_for_currency_rates() {
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "orderDate": 1519885604,
    }));

    let signature = SignatureGenerator::new(KEY).generate_for_currency_rates(&data);

    assert_eq!(signature, hmac_md5_reference("test_merch_n1;1519885604"));
}

#[test]
fn currency_rates_signature_ignores_currency_field() {
    let generator = SignatureGenerator::new(KEY);
    let data = object(json!({
        "merchantAccount": "test_merch_n1",
        "orderDate": 1519885604,
    }));
    let mut data_with_currency = data.clone();
    data_with_currency.insert("currency".into(), json!("USD"));

    assert_eq!(
        generator.generate_for_currency_rates(&data_with_currency),
        generator.generate_for_currency_rates(&data)
    );
}

#[test]
fn missing_required_key_signs_as_an_empty_string() {
    let generator = SignatureGenerator::new(KEY);

    assert_eq!(
        generator.generate_for_check_status(&Map::new()),
        generator.generate(&[json!(""), json!("")])
    );
}

#[test]
fn debug_output_hides_the_secret_key() {
    let debug = format!("{:?}", SignatureGenerator::new(KEY));

    assert!(!debug.contains(KEY));
}
