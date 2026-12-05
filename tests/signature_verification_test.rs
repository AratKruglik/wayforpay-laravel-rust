mod common;

use serde_json::json;
use wayforpay_laravel::signature::SignatureGenerator;

#[test]
fn it_verifies_correct_signature() {
    let generator = SignatureGenerator::new("secret");
    let params = [json!("data1"), json!("data2")];
    let signature = generator.generate(&params);

    assert!(generator.verify(&params, &signature));
}

#[test]
fn it_fails_invalid_signature() {
    let generator = SignatureGenerator::new("secret");
    let params = [json!("data1"), json!("data2")];

    assert!(!generator.verify(&params, "invalid"));
}

#[test]
fn verify_rejects_wrong_length_and_non_hex_signatures() {
    let generator = SignatureGenerator::new("secret");
    let params = [json!("data1")];
    let valid = generator.generate(&params);

    assert!(!generator.verify(&params, &valid[..2]));
    assert!(!generator.verify(&params, &valid[..30]));
    assert!(!generator.verify(&params, &format!("{valid}00")));
    assert!(!generator.verify(&params, &"zz".repeat(16)));
    assert!(!generator.verify(&params, ""));
}

#[test]
fn verify_never_succeeds_with_an_empty_or_blank_key() {
    let params = [json!("data1"), json!("data2")];

    for key in ["", "  ", "\t\n", "\u{a0}", "\u{3000}"] {
        let generator = SignatureGenerator::new(key);
        assert!(!generator.verify(&params, &generator.generate(&params)), "{key:?}");
    }
}

#[test]
fn verify_is_case_sensitive_like_php_hash_equals() {
    let generator = SignatureGenerator::new("secret");
    let params = [json!("data1")];
    let signature = generator.generate(&params);

    assert!(!generator.verify(&params, &signature.to_uppercase()));
}
