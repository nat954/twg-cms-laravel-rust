use laravel::prelude::*;

use crate::http::handlers::admin::{
    agent, entries, field_groups, forms, media, menus, options_pages, post_types, restorations, revisions, roles, seo,
    seo_examples, seo_suggestions, session, settings, site_templates, site_visits, sites, taxonomies, terms, tokens,
    users,
};
use crate::http::middleware::can;

/// The management API. The caller mounts it behind an authentication guard:
/// bearer tokens under `/api/v1/admin`, and the admin's session under `/admin/api`.
pub fn routes(route: &mut Router) {
    route.middleware(can("admin.access")).group(|route| {
        route.get("/me", session::show);
        route.get("/dashboard", session::dashboard);

        route.get("/tokens", tokens::index);
        route.post("/tokens", tokens::store);
        route.delete("/tokens/{token}", tokens::destroy);

        route.middleware(can("entries.view")).group(|route| {
            route.get("/entries", entries::index);
            route.get("/entries/blueprint", entries::blueprint);
            route.get("/entries/{entry}", entries::show);
            route.post("/entries", entries::store).middleware(can("entries.create"));
            route
                .put("/entries/{entry}", entries::update)
                .middleware(can("entries.edit"));
            route
                .patch("/entries/{entry}", entries::update)
                .middleware(can("entries.edit"));
            route
                .delete("/entries/{entry}", entries::destroy)
                .middleware(can("entries.delete"));
            route.post("/seo/analyze", seo::analyze);
            route
                .post("/seo/suggestions", seo_suggestions::store)
                .middleware(can("entries.edit"));

            route.get("/entries/{entry}/revisions", revisions::index);
            route.get("/revisions/{revision}", revisions::show);
            route
                .post("/revisions/{revision}/restoration", restorations::store)
                .middleware(can("entries.edit"));

            route.get("/terms", terms::index);
            route.get("/terms/{term}", terms::show);
            route.middleware(can("terms.manage")).group(|route| {
                route.post("/terms", terms::store);
                route.put("/terms/{term}", terms::update);
                route.delete("/terms/{term}", terms::destroy);
            });
        });

        route.middleware(can("media.view")).group(|route| {
            route.get("/media", media::index);
            route.get("/media/{media}", media::show);
            route
                .post("/media", media::store)
                .middleware(can("media.upload"))
                .middleware(media::upload_limit());
            route
                .put("/media/{media}", media::update)
                .middleware(can("media.upload"));
            route
                .delete("/media/{media}", media::destroy)
                .middleware(can("media.delete"));
        });

        route.get("/menus", menus::index).middleware(can("menus.manage"));
        route.middleware(can("menus.manage")).group(|route| {
            route.post("/menus", menus::store);
            route.get("/menus/{menu}", menus::show);
            route.put("/menus/{menu}", menus::update);
            route.delete("/menus/{menu}", menus::destroy);
        });

        route.get("/post-types", post_types::index);
        route.middleware(can("post_types.manage")).group(|route| {
            route.post("/post-types", post_types::store);
            route.put("/post-types/{post_type}", post_types::update);
            route.delete("/post-types/{post_type}", post_types::destroy);
        });

        route.get("/taxonomies", taxonomies::index);
        route.middleware(can("post_types.manage")).group(|route| {
            route.post("/taxonomies", taxonomies::store);
            route.put("/taxonomies/{taxonomy}", taxonomies::update);
            route.delete("/taxonomies/{taxonomy}", taxonomies::destroy);
        });

        route.middleware(can("fields.manage")).group(|route| {
            route.get("/field-groups", field_groups::index);
            route.get("/field-groups/export", field_groups::export);
            route.post("/field-groups/import", field_groups::import);
            route.post("/field-groups", field_groups::store);
            route.get("/field-groups/{field_group}", field_groups::show);
            route.put("/field-groups/{field_group}", field_groups::update);
            route.delete("/field-groups/{field_group}", field_groups::destroy);
        });

        route.middleware(can("entries.view")).group(|route| {
            route.get("/forms", forms::index);
            route.get("/forms/{form}", forms::show);
        });
        route.middleware(can("forms.manage")).group(|route| {
            route.post("/forms", forms::store);
            route.put("/forms/{form}", forms::update);
            route.delete("/forms/{form}", forms::destroy);
            route.post("/forms/{form}/copies", forms::copies::store);
        });
        route.middleware(can("forms.entries")).group(|route| {
            route.get("/forms/{form}/entries", forms::entries::index);
            route.get("/forms/{form}/entries/export", forms::exports::show);
            route.get("/form-entries/{form_entry}", forms::entries::show);
            route.put("/form-entries/{form_entry}", forms::entries::update);
            route.delete("/form-entries/{form_entry}", forms::entries::destroy);
            route.get("/form-entries/{form_entry}/files/{field}/{index}", forms::files::show);
        });

        route.get("/options-pages", options_pages::index);
        route.get("/options-pages/{options_page}/values", options_pages::values);
        route.put("/options-pages/{options_page}/values", options_pages::update_values);
        route.middleware(can("fields.manage")).group(|route| {
            route.post("/options-pages", options_pages::store);
            route.put("/options-pages/{options_page}", options_pages::update);
            route.delete("/options-pages/{options_page}", options_pages::destroy);
        });

        route.middleware(can("seo.manage")).group(|route| {
            route.get("/seo/settings", seo::settings);
            route.put("/seo/settings", seo::update_settings);
            route.post("/seo/examples", seo_examples::store);
            route.get("/seo/redirects", seo::redirects);
            route.post("/seo/redirects", seo::store_redirect);
            route.put("/seo/redirects/{redirect}", seo::update_redirect);
            route.delete("/seo/redirects/{redirect}", seo::destroy_redirect);
        });

        route.middleware(can("users.view")).group(|route| {
            route.get("/users", users::index);
            route.get("/users/{user}", users::show);
            route.post("/users", users::store).middleware(can("users.manage"));
            route
                .put("/users/{user}", users::update)
                .middleware(can("users.manage"));
            route
                .delete("/users/{user}", users::destroy)
                .middleware(can("users.manage"));
        });

        route.get("/roles", roles::index).middleware(can("users.view"));
        route.middleware(can("roles.manage")).group(|route| {
            route.post("/roles", roles::store);
            route.put("/roles/{role}", roles::update);
            route.delete("/roles/{role}", roles::destroy);
        });

        route.post("/site-visits", site_visits::store);

        route.middleware(can("agent.use")).group(|route| {
            route.get("/agent", agent::show);
            route.get("/agent/conversations", agent::conversations::index);
            route.post("/agent/conversations", agent::conversations::store);
            route.get("/agent/conversations/{conversation}", agent::conversations::show);
            route.delete("/agent/conversations/{conversation}", agent::conversations::destroy);
            route.post("/agent/conversations/{conversation}/messages", agent::messages::store);
            route.post("/agent/conversations/{conversation}/approvals", agent::approvals::store);
            route.post("/agent/transcriptions", agent::transcriptions::store);
            route.get("/agent/files", agent::files::index);
            route
                .post("/agent/files", agent::files::store)
                .middleware(agent::files::upload_limit());
            route
                .post("/agent/files/media", agent::files::media::store)
                .middleware(can("media.upload"));
            route.get("/agent/files/{file}", agent::files::show);
            route.delete("/agent/files/{file}", agent::files::destroy);
        });

        route.middleware(can("settings.manage")).group(|route| {
            route.get("/agent/settings", agent::settings::show);
            route.put("/agent/settings", agent::settings::update);
            route.get("/agent/models", agent::models::index);
        });

        route.middleware(can("sites.manage")).group(|route| {
            route.get("/sites", sites::index);
            route.post("/sites", sites::store);
            route.put("/sites/{site}", sites::update);
            route.delete("/sites/{site}", sites::destroy);
        });

        route.middleware(can("settings.manage")).group(|route| {
            route.get("/site-templates", site_templates::index);
            route.post(
                "/site-templates/{template}/applications",
                site_templates::applications::store,
            );
            route.get("/settings", settings::show);
            route.put("/settings", settings::update);
            route.get("/cache", settings::cache);
            route.delete("/cache", settings::flush_cache);
        });
    });
}
