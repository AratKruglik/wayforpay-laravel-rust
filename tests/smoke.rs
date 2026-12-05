mod common;

use laravel::testing::prelude::*;
use wayforpay_laravel::config::WayForPayConfig;

#[laravel::test(app = common::create)]
async fn application_boots_with_provider(app: Application) {
    assert_eq!(app.config().app.env.to_string(), "testing");
    assert_eq!(
        app.config().section::<WayForPayConfig>().merchant_account,
        "test_merch_n1"
    );
}

#[test]
fn charge_fixture_is_loadable() {
    assert_eq!(common::fixture("requests/charge_full.json")["call"], "charge");
}
