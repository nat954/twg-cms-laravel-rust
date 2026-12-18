use laravel::foundation::ApplicationBuilder;
use laravel::http::layer;
use laravel::prelude::*;
use laravel::{Application, inertia, model};
use tower_http::compression::CompressionLayer;

use crate::cms::schedule;
use crate::config::cms::Cms;

use crate::http::middleware::{HandleInertiaRequests, ProvideManagementApi, serve_site};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_ticks(|ticks, _| {
            ticks
                .every(PUBLISH_INTERVAL_SECONDS.seconds(), schedule::publish_due_everywhere)
                .name("publish-scheduled-entries")
                .immediately()
                .when(|host| host.is_server());
        })
        .with_middleware(|middleware, config| {
            if let Some(proxies) = &config.section::<Cms>().trusted_proxies {
                middleware.trust_proxies(proxies.split(',').map(str::trim).filter(|proxy| !proxy.is_empty()));
            }

            middleware.prepend(serve_site);
            middleware.prepend(layer(ProvideManagementApi));
            middleware.append(layer(CompressionLayer::new()));

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

/// How often the server looks for scheduled entries whose time has come.
const PUBLISH_INTERVAL_SECONDS: i64 = 30;

pub fn create() -> Application {
    configure().create()
}
