//! How unsaved SEO settings would title and describe a real page of the site.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::content::Presenter;
use crate::cms::seo::{self, EntrySeo, Page, SeoSettings};
use crate::cms::terms;
use crate::models::{Entry, EntryStatus, Term};

#[laravel::input]
#[validate(authenticated)]
pub struct Example {
    settings: Value,
    /// `home`, `post_type:{slug}` or `taxonomy:{slug}`.
    #[validate(required)]
    subject: String,
}

pub async fn store(Valid(input): Valid<Example>) -> laravel::Result<Json<Value>> {
    let Ok(settings) = super::submitted::<SeoSettings>(&input.settings) else {
        invalid!(settings => "The SEO settings are not in the expected shape.");
    };
    let presenter = Presenter::load(true).await?;
    let general = &presenter.general;
    let blank = EntrySeo::default();

    let (title, description, url, sample) = match input.subject.split_once(':') {
        Some(("taxonomy", slug)) => {
            let taxonomy = presenter.taxonomies.get(slug).or_abort(404)?;
            let term = Term::query()
                .filter(Term::taxonomy.eq(slug))
                .order_by(Term::id)
                .first()
                .await?;

            let Some(term) = term else {
                return Ok(Json(
                    json!({ "data": null, "missing": format!("Add a {} to see an example.", taxonomy.singular_name.to_lowercase()) }),
                ));
            };
            let path = terms::path(taxonomy, &term, &presenter.languages, &presenter.term_parents)
                .unwrap_or_else(|| format!("/{}", term.slug));
            let head = seo::term_head(taxonomy, &term, &path, general, &settings);

            (
                text(&head["title"]),
                text(&head["description"]),
                text(&head["canonical"]),
                term.name,
            )
        }
        Some(("post_type", slug)) => {
            let post_type = presenter.post_types.get(slug).or_abort(404)?;
            let entry = Entry::query()
                .filter(Entry::post_type.eq(slug))
                .filter(Entry::status.ne(EntryStatus::Trash))
                .filter(Entry::id.ne(general.front_page_id.unwrap_or_default()))
                .order_by(Entry::updated_at.desc())
                .first()
                .await?;

            let Some(entry) = entry else {
                return Ok(Json(
                    json!({ "data": null, "missing": format!("Add a {} to see an example.", post_type.singular_name.to_lowercase()) }),
                ));
            };
            let meta = seo::meta(&Page::of(&entry, &blank, &presenter), general, &settings);

            (meta.title, meta.description, meta.url, entry.title)
        }
        _ => {
            let front_page = match general.front_page_id {
                Some(id) => Entry::find(id).await?,
                None => None,
            };
            let page = match &front_page {
                Some(entry) => Page::of(entry, &blank, &presenter),
                None => Page {
                    title: &general.site_name,
                    excerpt: None,
                    body: String::new(),
                    post_type: "page",
                    path: "/".to_owned(),
                    is_front_page: true,
                    featured_media_id: None,
                    seo: &blank,
                },
            };
            let meta = seo::meta(&page, general, &settings);

            (meta.title, meta.description, meta.url, "Home page".to_owned())
        }
    };

    Ok(Json(json!({ "data": {
        "title": title,
        "description": description,
        "canonical": url,
        "site_name": general.site_name,
        "sample": sample,
    } })))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
