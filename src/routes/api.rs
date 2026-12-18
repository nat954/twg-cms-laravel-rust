use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::cms::access::ApiTokens;
use crate::http::handlers::admin::agent;
use crate::http::handlers::api::{auth, entries, events, forms, mcp, media, menus, options, paths, seo, site, terms};
use crate::http::middleware::content_access;
use crate::routes::admin;

pub fn routes(route: &mut Router) {
    route
        .post("/mcp", mcp::store)
        .middleware(Authenticate::via::<ApiTokens>());
    route
        .post("/mcp/files", mcp::files::store)
        .middleware(Authenticate::via::<ApiTokens>())
        .middleware(agent::files::upload_limit());

    route.prefix("/v1").group(|route| {
        route.prefix("/auth").group(|route| {
            route
                .post("/login", auth::login)
                .middleware(Throttle::per_minute(20).bucket("auth"));
            route
                .post("/register", auth::register)
                .middleware(Throttle::per_minute(10).bucket("auth"));

            route.middleware(Authenticate::via::<ApiTokens>()).group(|route| {
                route.get("/me", auth::me);
                route.post("/logout", auth::logout);
            });
        });

        route
            .prefix("/forms/{form}")
            .middleware(Throttle::per_minute(10).bucket("forms"))
            .middleware(forms::upload_limit())
            .group(|route| {
                route.post("/submissions", forms::submissions::store);
                route.post("/validation", forms::validations::store);
            });

        route
            .prefix("/admin")
            .middleware(Authenticate::via::<ApiTokens>())
            .group(admin::routes);

        route
            .middleware(Authenticate::via::<ApiTokens>().optional())
            .middleware(content_access)
            .group(|route| {
                route.get("/site", site::show);
                route.get("/events", events::index);
                route.get("/resolve", paths::show);
                route.get("/entries/{post_type}", entries::index);
                route.get("/entries/{post_type}/{entry}", entries::show);
                route.get("/terms/{taxonomy}", terms::index);
                route.get("/terms/{taxonomy}/{term}", terms::show);
                route.get("/forms/{form}", forms::show);
                route.get("/menus", menus::index);
                route.get("/menus/{menu}", menus::show);
                route.get("/options", options::index);
                route.get("/options/{page}", options::show);
                route.get("/media/{media}", media::show);
                route.get("/seo/sitemap", seo::sitemap);
                route.get("/seo/redirects", seo::redirects);
            });
    });
}
