mod common;

use std::fs;
use std::path::PathBuf;

use laravel::testing::prelude::*;

const VARIABLES: [&str; 6] = [
    "WAYFORPAY_MERCHANT_ACCOUNT=",
    "WAYFORPAY_SECRET_KEY=",
    "WAYFORPAY_MERCHANT_DOMAIN=",
    "WAYFORPAY_TIMEOUT=30",
    "WAYFORPAY_HOLD_TIMEOUT=",
    "WAYFORPAY_DEBUG=false",
];

fn temp_base_path(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("wayforpay-install-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn app_in(base_path: &std::path::Path) -> Application {
    common::configure()
        .with_env("APP_BASE_PATH", base_path.to_string_lossy())
        .create()
}

fn count(contents: &str, variable: &str) -> usize {
    contents.lines().filter(|line| line.starts_with(variable)).count()
}

#[laravel::test]
async fn install_adds_missing_variables_once() {
    let base_path = temp_base_path("once");
    fs::write(base_path.join(".env.example"), "APP_NAME=Laravel").unwrap();
    let app = app_in(&base_path);

    app.command("wayforpay:install")
        .await
        .assert_successful()
        .assert_output_contains("WAYFORPAY_SECRET_KEY")
        .assert_output_contains("WAYFORPAY_DEBUG");
    app.command("wayforpay:install").await.assert_successful();

    let contents = fs::read_to_string(base_path.join(".env.example")).unwrap();
    assert!(contents.starts_with("APP_NAME=Laravel\n"));
    for variable in VARIABLES {
        assert_eq!(count(&contents, variable), 1, "{variable} in:\n{contents}");
    }
    fs::remove_dir_all(&base_path).unwrap();
}

#[laravel::test]
async fn install_keeps_variables_the_file_already_has() {
    let base_path = temp_base_path("existing");
    fs::write(
        base_path.join(".env.example"),
        "WAYFORPAY_TIMEOUT=60\nWAYFORPAY_SECRET_KEY=abc\n",
    )
    .unwrap();

    app_in(&base_path)
        .command("wayforpay:install")
        .await
        .assert_successful();

    let contents = fs::read_to_string(base_path.join(".env.example")).unwrap();
    assert!(contents.contains("WAYFORPAY_TIMEOUT=60\n"));
    assert!(contents.contains("WAYFORPAY_SECRET_KEY=abc\n"));
    assert_eq!(count(&contents, "WAYFORPAY_TIMEOUT"), 1);
    assert_eq!(count(&contents, "WAYFORPAY_SECRET_KEY"), 1);
    assert_eq!(count(&contents, "WAYFORPAY_DEBUG=false"), 1);
    fs::remove_dir_all(&base_path).unwrap();
}

#[laravel::test]
async fn install_creates_env_example_when_missing() {
    let base_path = temp_base_path("missing");

    app_in(&base_path)
        .command("wayforpay:install")
        .await
        .assert_successful();

    let contents = fs::read_to_string(base_path.join(".env.example")).unwrap();
    for variable in VARIABLES {
        assert_eq!(count(&contents, variable), 1, "{variable} in:\n{contents}");
    }
    fs::remove_dir_all(&base_path).unwrap();
}
