mod common;

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use wayforpay_laravel::SignatureGenerator;
use wayforpay_laravel::client_ip::current_client_ip;
use wayforpay_laravel::config::WayForPayConfig;
use wayforpay_laravel::contracts::{MmsServiceInterface, WayForPayInterface};
use wayforpay_laravel::mms::MmsService;
use wayforpay_laravel::service::WayForPayService;

const SECRET: &str = "flk3409refn54t54t*FNJRET";

fn _contracts_are_object_safe(_: &dyn WayForPayInterface, _: &dyn MmsServiceInterface) {}

fn short_timeout() -> Application {
    common::configure().with_env("WAYFORPAY_TIMEOUT", "5").create()
}

fn with_ip_routes() -> ApplicationBuilder {
    async fn client_ip() -> String {
        current_client_ip().unwrap_or_default()
    }

    common::configure().with_routing(|routing, _| {
        routing.web(|route| {
            route.get("/ip", client_ip);
        });
        routing.api(|route| {
            route.get("/ip", client_ip);
        });
    })
}

fn ip_app() -> Application {
    with_ip_routes().create()
}

#[laravel::test(app = common::create)]
async fn provider_registers_services(app: Application) {
    app.scope(async || {
        laravel::resolve::<SignatureGenerator>().await.unwrap();
        laravel::resolve::<WayForPayService>().await.unwrap();
        laravel::resolve::<MmsService>().await.unwrap();
    })
    .await;
}

#[laravel::test(app = common::create)]
async fn services_are_singletons(app: Application) {
    assert!(std::ptr::eq(
        &*app.resolve::<SignatureGenerator>().await,
        &*app.resolve::<SignatureGenerator>().await
    ));
    assert!(std::ptr::eq(
        &*app.resolve::<WayForPayService>().await,
        &*app.resolve::<WayForPayService>().await
    ));
    assert!(std::ptr::eq(
        &*app.resolve::<MmsService>().await,
        &*app.resolve::<MmsService>().await
    ));
}

#[laravel::test(app = common::create)]
async fn signature_generator_uses_configured_secret(app: Application) {
    let resolved = app.resolve::<SignatureGenerator>().await;
    let params = [serde_json::json!("a"), serde_json::json!(1)];

    assert_eq!(
        resolved.generate(&params),
        SignatureGenerator::new(SECRET).generate(&params)
    );
}

#[laravel::test(app = common::create)]
async fn config_reads_env(app: Application) {
    let config = app.config().section::<WayForPayConfig>();

    assert_eq!(config.merchant_account, "test_merch_n1");
    assert_eq!(config.merchant_domain, "www.market.ua");
    assert_eq!(config.secret_key, SECRET);
    assert_eq!(config.timeout, 30.seconds());
    assert_eq!(config.default_hold_timeout, None);
    assert!(!config.debug);
}

#[laravel::test(app = short_timeout)]
async fn config_reads_timeout_from_env(app: Application) {
    assert_eq!(app.config().section::<WayForPayConfig>().timeout, 5.seconds());
}

#[laravel::test]
async fn config_reads_hold_timeout_and_debug_from_env() {
    let app = common::configure()
        .with_envs([("WAYFORPAY_HOLD_TIMEOUT", "604800"), ("WAYFORPAY_DEBUG", "true")])
        .create();
    let config = app.config().section::<WayForPayConfig>();

    assert_eq!(config.default_hold_timeout, Some(604800));
    assert!(config.debug);
}

#[laravel::test(app = common::create)]
async fn config_debug_masks_secret(app: Application) {
    let printed = format!("{:?}", app.config().section::<WayForPayConfig>());

    assert!(!printed.contains(SECRET));
    assert!(printed.contains("\"***\""));
    assert!(printed.contains("test_merch_n1"));
}

#[laravel::test(app = ip_app)]
async fn web_requests_capture_client_ip(app: Application) {
    app.get("/ip")
        .with_ip([203, 0, 113, 7])
        .await
        .assert_ok()
        .assert_see("203.0.113.7");
}

#[laravel::test(app = ip_app)]
async fn api_requests_capture_client_ip(app: Application) {
    app.get("/api/ip")
        .with_ip([198, 51, 100, 2])
        .await
        .assert_ok()
        .assert_see("198.51.100.2");
}

#[laravel::test(app = common::create)]
async fn client_ip_is_none_outside_a_request(app: Application) {
    assert_eq!(app.scope(async || current_client_ip()).await, None);
}

#[test]
fn client_ip_is_none_without_a_context() {
    assert_eq!(current_client_ip(), None);
}

#[laravel::test(app = common::create)]
async fn mms_contract_resolves_to_the_concrete_singleton(app: Application) {
    let contract = app.resolve::<dyn MmsServiceInterface>().await;
    let concrete = app.resolve::<MmsService>().await;

    assert!(std::ptr::addr_eq(&*contract, &*concrete));
}

#[laravel::test(app = common::create)]
async fn mms_contract_is_a_singleton(app: Application) {
    assert!(std::ptr::addr_eq(
        &*app.resolve::<dyn MmsServiceInterface>().await,
        &*app.resolve::<dyn MmsServiceInterface>().await
    ));
}

#[laravel::test(app = common::create)]
async fn way_for_pay_contract_resolves_to_the_concrete_singleton(app: Application) {
    let contract = app.resolve::<dyn WayForPayInterface>().await;
    let concrete = app.resolve::<WayForPayService>().await;

    assert!(std::ptr::addr_eq(&*contract, &*concrete));
}

#[laravel::test(app = common::create)]
async fn way_for_pay_contract_is_a_singleton(app: Application) {
    assert!(std::ptr::addr_eq(
        &*app.resolve::<dyn WayForPayInterface>().await,
        &*app.resolve::<dyn WayForPayInterface>().await
    ));
}
