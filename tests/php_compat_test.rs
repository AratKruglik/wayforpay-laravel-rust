mod common;

use serde_json::{Value, json};
use wayforpay_laravel::php::{
    filter_validate_email, filter_validate_url, htmlspecialchars, implode, json_encode, parse_multipart_form_data,
    parse_str, parse_url_scheme, php_float_to_string, to_php_int, to_php_string,
};

fn rows(value: &Value) -> &Vec<Value> {
    value.as_array().expect("fixture rows")
}

#[test]
fn php_strings_match_php() {
    let fixture = common::fixture("php_strings.json");
    for row in rows(&fixture) {
        let input = &row["input"];
        assert_eq!(
            to_php_string(input),
            row["php_string"].as_str().unwrap(),
            "(string) of {input}"
        );
        assert_eq!(
            json_encode(input),
            row["json_encode"].as_str().unwrap(),
            "json_encode of {input}"
        );
    }
}

#[test]
fn fixture_numbers_keep_php_types() {
    let fixture = common::fixture("php_strings.json");
    let inputs: Vec<&Value> = rows(&fixture).iter().map(|row| &row["input"]).collect();
    let float_100 = inputs.iter().find(|v| v.as_f64() == Some(100.0) && v.is_f64());
    let int_100 = inputs.iter().find(|v| v.as_u64() == Some(100));
    let negative_zero = inputs
        .iter()
        .find(|v| v.is_f64() && v.as_f64().unwrap().to_bits() == (-0.0f64).to_bits());
    assert!(float_100.is_some());
    assert!(int_100.is_some());
    assert!(negative_zero.is_some());
    let precise: Value = serde_json::from_str("123456789012345.67").unwrap();
    assert_eq!(precise.as_f64().unwrap().to_bits(), 123456789012345.67f64.to_bits());
}

#[test]
fn filters_match_php() {
    let fixture = common::fixture("filters.json");
    let url_rows = rows(&fixture["url"]);
    let email_rows = rows(&fixture["email"]);
    assert!(!url_rows.is_empty() && !email_rows.is_empty());
    for row in url_rows {
        let input = row["input"].as_str().unwrap();
        assert_eq!(
            filter_validate_url(input),
            row["valid"].as_bool().unwrap(),
            "url {input:?}"
        );
    }
    for row in email_rows {
        let input = row["input"].as_str().unwrap();
        assert_eq!(
            filter_validate_email(input),
            row["valid"].as_bool().unwrap(),
            "email {input:?}"
        );
    }
}

#[test]
fn htmlspecialchars_matches_php() {
    let fixture = common::fixture("html.json");
    for row in rows(&fixture) {
        let input = row["input"].as_str().unwrap();
        assert_eq!(htmlspecialchars(input), row["escaped"].as_str().unwrap(), "{input:?}");
    }
}

#[test]
fn php_float_to_string_formats_like_php_precision_14() {
    assert_eq!(php_float_to_string(100.0), "100");
    assert_eq!(php_float_to_string(0.1 + 0.2), "0.3");
    assert_eq!(php_float_to_string(1e15), "1.0E+15");
    assert_eq!(php_float_to_string(1e-7), "1.0E-7");
    assert_eq!(php_float_to_string(99.99), "99.99");
    assert_eq!(php_float_to_string(1234567.891), "1234567.891");
    assert_eq!(php_float_to_string(-0.0), "-0");
    assert_eq!(php_float_to_string(f64::INFINITY), "INF");
    assert_eq!(php_float_to_string(f64::NEG_INFINITY), "-INF");
    assert_eq!(php_float_to_string(f64::NAN), "NAN");
    assert_eq!(php_float_to_string(-703255551729005.0), "-7.0325555172900E+14");
    assert_eq!(php_float_to_string(123456789012345.0), "1.2345678901234E+14");
    assert_eq!(php_float_to_string(123456789012003.0), "1.23456789012E+14");
}

#[test]
fn json_encode_escapes_like_php() {
    assert_eq!(
        json_encode(&json!({"name": "Тест/1"})),
        "{\"name\":\"\\u0422\\u0435\\u0441\\u0442\\/1\"}"
    );
    assert_eq!(json_encode(&json!("\u{7f}\u{8}\u{c}\r\\")), "\"\u{7f}\\b\\f\\r\\\\\"");
    assert_eq!(json_encode(&json!({})), "[]");
    assert_eq!(json_encode(&json!(1e17)), "1.0e+17");
    assert_eq!(json_encode(&json!(1e16)), "10000000000000000");
    assert_eq!(json_encode(&json!(-1754687317532807.2)), "-1754687317532807.2");
}

#[test]
fn implode_joins_php_strings() {
    assert_eq!(
        implode(";", &[json!("a"), json!(100.0), json!(2), json!(null), json!(true)]),
        "a;100;2;;1"
    );
    assert_eq!(implode(";", &[]), "");
}

#[test]
fn parse_url_scheme_matches_php_parse_url() {
    assert_eq!(parse_url_scheme("https://example.com").as_deref(), Some("https"));
    assert_eq!(parse_url_scheme("HTTP://x").as_deref(), Some("HTTP"));
    assert_eq!(parse_url_scheme("mailto:user@example.com").as_deref(), Some("mailto"));
    assert_eq!(parse_url_scheme("example.com"), None);
    assert_eq!(parse_url_scheme("//example.com"), None);
    assert_eq!(parse_url_scheme("example.com:80"), None);
    assert_eq!(parse_url_scheme("http:"), Some("http".to_string()));
}

#[test]
fn to_php_int_casts_like_php() {
    let cases: [(Value, i64); 22] = [
        (json!(1101), 1101),
        (json!(-5), -5),
        (json!(1101.9), 1101),
        (json!(-1.9), -1),
        (json!(1e19), -8_446_744_073_709_551_616),
        (json!(18_446_744_073_709_551_615_u64), 0),
        (json!("1101"), 1101),
        (json!(" \t1101abc"), 1101),
        (json!("+7"), 7),
        (json!("-7.9"), -7),
        (json!("1e3"), 1000),
        (json!(".5"), 0),
        (json!("abc"), 0),
        (json!(""), 0),
        (json!("9999999999999999999"), i64::MAX),
        (json!("-9999999999999999999"), i64::MIN),
        (json!(true), 1),
        (json!(false), 0),
        (Value::Null, 0),
        (json!([]), 0),
        (json!([0]), 1),
        (json!({"a": 1}), 1),
    ];
    for (input, expected) in cases {
        assert_eq!(to_php_int(&input), expected, "(int) of {input}");
    }
}

#[test]
fn to_php_string_of_json_decoded_big_integers_matches_php() {
    let fixture = common::fixture("json_decode_strings.json");
    for row in rows(&fixture) {
        let json = row["json"].as_str().unwrap();
        let decoded: Value = serde_json::from_str(json).unwrap();
        assert_eq!(to_php_string(&decoded), row["php_string"].as_str().unwrap(), "{json}");
    }
}

/// `JSON_FORCE_OBJECT` in the fixture writes PHP lists as objects keyed by index.
fn force_object(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Object(
            items
                .into_iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), force_object(item)))
                .collect(),
        ),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, force_object(v))).collect()),
        other => other,
    }
}

#[test]
fn parse_str_matches_php() {
    let fixture = common::fixture("parse_str.json");
    for row in rows(&fixture) {
        let input = row["input"].as_str().unwrap();
        let expected: Value = serde_json::from_str(row["result"].as_str().unwrap()).unwrap();
        let parsed = force_object(Value::Object(parse_str(input.as_bytes(), 1000)));
        assert_eq!(parsed, expected, "{input}");
        assert_eq!(
            parsed.as_object().unwrap().keys().collect::<Vec<_>>(),
            expected.as_object().unwrap().keys().collect::<Vec<_>>(),
            "key order of {input}"
        );
    }
}

#[test]
fn parse_str_turns_php_lists_into_json_arrays() {
    assert_eq!(
        Value::Object(parse_str(b"a[]=1&a[]=2&b[x][]=3&c[0]=4&c[2]=5", 1000)),
        json!({"a": ["1", "2"], "b": {"x": ["3"]}, "c": {"0": "4", "2": "5"}})
    );
}

#[test]
fn parse_str_limits_match_php() {
    let fixture = common::fixture("parse_str_limits.json");
    let max_input_vars = usize::try_from(fixture["max_input_vars"].as_u64().unwrap()).unwrap();
    for row in rows(&fixture["rows"]) {
        let input = row["input"].as_str().unwrap();
        let expected: Value = serde_json::from_str(row["result"].as_str().unwrap()).unwrap();
        let parsed = force_object(Value::Object(parse_str(input.as_bytes(), max_input_vars)));
        assert_eq!(parsed, expected, "{}", &input[..input.len().min(60)]);
    }
}

#[test]
fn parse_str_stops_at_max_input_vars_in_linear_time() {
    let input = "a[]=1&".repeat(100_000);
    let started = std::time::Instant::now();

    let parsed = parse_str(input.as_bytes(), 1000);

    assert_eq!(parsed["a"].as_array().unwrap().len(), 1000);
    let big = parse_str(input.as_bytes(), usize::MAX);
    assert_eq!(big["a"].as_array().unwrap().len(), 100_000);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn parse_str_drops_an_append_after_the_largest_index() {
    assert_eq!(
        Value::Object(parse_str(b"a[9223372036854775807]=x&a[]=y", 1000)),
        json!({"a": {"9223372036854775807": "x"}})
    );
}

#[test]
fn multipart_text_fields_follow_php_rules() {
    let body = "preamble\r\n--XyZ\r\nContent-Disposition: form-data; name=\"a.b\"\r\n\r\n  one  \r\n\
                --XyZ\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x.txt\"\r\nContent-Type: text/plain\r\n\r\nskip\r\n\
                --XyZ\r\ncontent-disposition: form-data; name=list[]\r\n\r\n\r\n\
                --XyZ\r\nContent-Disposition: form-data; name=\"list[]\"\r\n\r\nline\r\nbreak\r\n--XyZ--\r\n";

    let fields = parse_multipart_form_data(body.as_bytes(), "multipart/form-data; boundary=\"XyZ\"", 1000);

    assert_eq!(
        Value::Object(fields),
        json!({"a_b": "  one  ", "list": ["", "line\r\nbreak"]})
    );
    assert!(parse_multipart_form_data(body.as_bytes(), "multipart/form-data; boundary=XyZ", 1).len() == 1);
    assert!(parse_multipart_form_data(body.as_bytes(), "multipart/form-data", 1000).is_empty());
}
