use laravel::prelude::*;

use crate::http::handlers::{seo_files, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/robots.txt", seo_files::robots);
    route.get("/sitemap.xml", seo_files::sitemap);

    route.fallback(async || laravel::abort(404));
}
