use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::panel::{self, login, screens, site_visits};
use crate::http::handlers::seo_files;
use crate::routes::admin;

pub fn routes(route: &mut Router) {
    route.redirect("/", "/admin");
    route.get("/robots.txt", seo_files::robots);
    route.get("/sitemap.xml", seo_files::sitemap);

    route.prefix("/admin").group(|route| {
        route.middleware(RedirectIfAuthenticated).group(|route| {
            route.get("/login", login::create);
            route.post("/login", login::store);
        });

        route.get("/switch", site_visits::show);

        route.middleware(Authenticate).group(|route| {
            route.post("/logout", login::destroy);
            route.prefix("/api").group(admin::routes);
            route.get("/", panel::show);
            route.get("/{*path}", screens::show);
        });
    });

    route.fallback(async || laravel::abort(404));
}
