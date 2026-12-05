mod common;

use laravel::testing::prelude::*;

#[laravel::test(app = common::create)]
async fn application_boots_with_provider(app: Application) {
    assert_eq!(app.config().app.env.to_string(), "testing");
}

#[test]
fn charge_fixture_is_loadable() {
    assert_eq!(common::fixture("requests/charge_full.json")["call"], "charge");
}
