//! Port of `WayForPayServiceProvider.php`.

use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::client_ip::CaptureClientIp;
use crate::config::WayForPayConfig;
use crate::contracts::{MmsServiceInterface, WayForPayInterface};
use crate::mms::MmsService;
use crate::service::WayForPayService;
use crate::signature::SignatureGenerator;

pub struct WayForPayServiceProvider;

impl ServiceProvider for WayForPayServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));

        app.singleton(async |app| {
            Ok(SignatureGenerator::new(
                app.config().section::<WayForPayConfig>().secret_key.clone(),
            ))
        });
        app.singleton(async |app| {
            let signature = app.resolve::<SignatureGenerator>().await?;
            Ok(WayForPayService::new(signature, app.config().section()))
        });
        app.singleton_as(async |app| Ok(app.resolve::<WayForPayService>().await? as Arc<dyn WayForPayInterface>));
        app.singleton(async |app| {
            let signature = app.resolve::<SignatureGenerator>().await?;
            Ok(MmsService::new(signature, app.config().section()))
        });
        app.singleton_as(async |app| Ok(app.resolve::<MmsService>().await? as Arc<dyn MmsServiceInterface>));

        app.middleware().web(|web| {
            web.append(CaptureClientIp);
        });
        app.middleware().api(|api| {
            api.append(CaptureClientIp);
        });
    }
}
