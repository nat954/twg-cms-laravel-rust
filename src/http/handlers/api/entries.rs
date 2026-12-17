use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::previewing;
use crate::cms::cache;
use crate::cms::content::Presenter;
use crate::cms::seo::{self, SeoSettings};
use crate::models::{Entry, EntryStatus, PostType, Setting, User};

#[laravel::query]
#[derive(Debug)]
pub struct EntryFilters {
    #[default = 1]
    #[validate(min_value(1))]
    page: u32,
    #[default = 10]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
    search: Option<String>,
    slug: Option<String>,
    parent: Option<u64>,
    author: Option<u64>,
    /// Comma-separated IDs to return, and nothing else.
    include: Option<String>,
    /// Comma-separated IDs to leave out.
    exclude: Option<String>,
    /// `date`, `modified`, `title`, `menu_order`, or `id`.
    orderby: Option<String>,
    /// `asc` or `desc`.
    order: Option<String>,
    /// A top-level custom field to match against `meta_value`.
    meta_key: Option<String>,
    meta_value: Option<String>,
    #[default]
    preview: bool,
}

pub async fn index(
    auth: Auth<User>,
    Params(post_type): Params<String>,
    Query(filters): Query<EntryFilters>,
    request: Request,
) -> laravel::Result<Response> {
    let preview = previewing(&auth, &request, filters.preview).await?;
    let key = (!preview).then(|| format!("entries:{post_type}:{filters:?}"));

    cache::respond(&request, key, async {
        let post_type = public_post_type(&post_type).await?;

        let mut query = Entry::query().filter(Entry::post_type.eq(&post_type.slug));

        query = if preview {
            query.filter(Entry::status.ne(EntryStatus::Trash))
        } else {
            query
                .filter(Entry::status.eq(EntryStatus::Published))
                .filter(Entry::published_at.is_null() | Entry::published_at.le(laravel::now()))
        };

        if let Some(search) = &filters.search {
            query = query.filter(
                Entry::title.contains(search) | Entry::content.contains(search) | Entry::excerpt.contains(search),
            );
        }
        if let Some(slug) = &filters.slug {
            query = query.filter(Entry::slug.eq(slug));
        }
        if let Some(parent) = filters.parent {
            query = if parent == 0 {
                query.filter(Entry::parent_id.is_null())
            } else {
                query.filter(Entry::parent_id.eq(parent))
            };
        }
        if let Some(author) = filters.author {
            query = query.filter(Entry::author_id.eq(author));
        }
        if let Some(include) = &filters.include {
            query = query.filter(Entry::id.is_in(ids(include)));
        }
        if let Some(exclude) = &filters.exclude {
            query = query.filter(Entry::id.is_not_in(ids(exclude)));
        }
        if let (Some(key), Some(value)) = (&filters.meta_key, &filters.meta_value)
            && key
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            query = query.filter(Entry::fields.path(key).eq(value.as_str()));
        }

        let total = query.clone().count().await?;

        let descending = match filters.order.as_deref() {
            Some("asc") => false,
            Some("desc") => true,
            _ => !matches!(filters.orderby.as_deref(), Some("title" | "menu_order")),
        };

        query = match (filters.orderby.as_deref(), descending) {
            (Some("title"), false) => query.order_by(Entry::title),
            (Some("title"), true) => query.order_by(Entry::title.desc()),
            (Some("menu_order"), false) => query.order_by(Entry::menu_order),
            (Some("menu_order"), true) => query.order_by(Entry::menu_order.desc()),
            (Some("modified"), false) => query.order_by(Entry::updated_at),
            (Some("modified"), true) => query.order_by(Entry::updated_at.desc()),
            (Some("id"), _) => query,
            (_, false) => query.order_by(Entry::published_at),
            (_, true) => query.order_by(Entry::published_at.desc()),
        };
        query = if descending {
            query.order_by(Entry::id.desc())
        } else {
            query.order_by(Entry::id)
        };

        let per_page = u64::from(filters.per_page);
        let entries = query
            .limit(per_page)
            .offset(u64::from(filters.page - 1) * per_page)
            .get()
            .await?;

        Ok(json!({
            "data": Presenter::load(preview).await?.entries(&entries).await?,
            "meta": {
                "total": total,
                "page": filters.page,
                "per_page": filters.per_page,
                "last_page": total.div_ceil(per_page).max(1),
            },
        }))
    })
    .await
}

#[laravel::query]
pub struct Preview {
    #[default]
    preview: bool,
}

/// Finds one entry by its ID or its slug.
pub async fn show(
    auth: Auth<User>,
    Params((post_type, entry)): Params<(String, String)>,
    Query(query): Query<Preview>,
    request: Request,
) -> laravel::Result<Response> {
    let preview = previewing(&auth, &request, query.preview).await?;
    let key = (!preview).then(|| format!("entry:{post_type}:{entry}"));

    cache::respond(&request, key, async {
        let post_type = public_post_type(&post_type).await?;

        let by_type = Entry::query().filter(Entry::post_type.eq(&post_type.slug));
        let found = match entry.parse::<u64>() {
            Ok(id) => by_type.filter(Entry::id.eq(id)).first().await?,
            Err(_) => {
                by_type
                    .filter(Entry::slug.eq(&entry))
                    .order_by(Entry::id)
                    .first()
                    .await?
            }
        };

        let entry = found.filter(|entry| visible(entry, preview)).or_abort(404)?;

        Ok(json!({ "data": detailed(&entry, preview).await? }))
    })
    .await
}

pub(crate) fn visible(entry: &Entry, preview: bool) -> bool {
    if preview {
        entry.status != EntryStatus::Trash
    } else {
        entry.is_live()
    }
}

/// An entry with everything a page needs, including its `<head>` metadata.
pub(crate) async fn detailed(entry: &Entry, preview: bool) -> laravel::Result<Value> {
    let presenter = Presenter::load(preview).await?;
    let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;

    let mut presented = presenter.entry(entry).await?;
    presented["seo"] = seo::head(entry, &presenter, &settings).await?;

    Ok(presented)
}

async fn public_post_type(slug: &str) -> laravel::Result<PostType> {
    PostType::first_where(PostType::slug.eq(slug))
        .await?
        .filter(|post_type| post_type.is_public)
        .or_abort(404)
}

fn ids(list: &str) -> Vec<u64> {
    list.split(',').filter_map(|id| id.trim().parse().ok()).collect()
}
