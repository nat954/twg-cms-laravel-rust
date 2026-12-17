use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde_json::{Value, json};

use super::{Listing, reject_invalid_fields};
use crate::cms::content::{self, Presenter, Schema, entry_location, unique_slug};
use crate::cms::fields::{self, FieldErrors};
use crate::cms::location::{Location, Target};
use crate::cms::seo::{self, EntrySeo};
use crate::cms::settings::General;
use crate::cms::{access, revisions, schedule, terms};
use crate::models::{Entry, EntryStatus, Media, PostType, User};

#[laravel::query]
pub struct EntryFilters {
    post_type: Option<String>,
    status: Option<EntryStatus>,
    author: Option<u64>,
    parent: Option<u64>,
}

pub async fn index(
    Query(listing): Query<Listing>,
    Query(filters): Query<EntryFilters>,
) -> laravel::Result<Json<Value>> {
    let mut query = Entry::query();

    if let Some(post_type) = &filters.post_type {
        query = query.filter(Entry::post_type.eq(post_type));
    }
    query = match filters.status {
        Some(status) => query.filter(Entry::status.eq(status)),
        None => query.filter(Entry::status.ne(EntryStatus::Trash)),
    };
    if let Some(author) = filters.author {
        query = query.filter(Entry::author_id.eq(author));
    }
    if let Some(parent) = filters.parent {
        query = query.filter(Entry::parent_id.eq(parent));
    }
    if let Some(search) = &listing.search {
        query = query.filter(Entry::title.contains(search) | Entry::slug.contains(search));
    }

    let total = query.clone().count().await?;
    let entries = query
        .order_by(Entry::updated_at.desc())
        .order_by(Entry::id.desc())
        .limit(u64::from(listing.per_page))
        .offset(listing.offset())
        .get()
        .await?;

    let authors = User::find_many(entries.iter().filter_map(|entry| entry.author_id).collect::<Vec<_>>()).await?;

    let rows: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "post_type": entry.post_type,
                "parent_id": entry.parent_id,
                "title": entry.title,
                "slug": entry.slug,
                "path": entry.path,
                "status": entry.status,
                "author": authors.iter().find(|author| Some(author.id) == entry.author_id).map(|author| json!({ "id": author.id, "name": author.name })),
                "published_at": entry.published_at,
                "updated_at": entry.updated_at,
            })
        })
        .collect();

    Ok(Json(json!({ "data": rows, "meta": listing.meta(total) })))
}

/// An entry as stored, with the field definitions its editor should show.
pub async fn show(entry: Entry) -> laravel::Result<Json<Value>> {
    let presenter = Presenter::load(true).await?;
    let groups: Vec<Value> = presenter
        .schema
        .groups_for(&entry_location(&entry, &presenter.general))
        .into_iter()
        .map(|group| json!({ "key": group.key, "title": group.title, "position": group.position, "fields": presenter.schema.resolve(&group.fields) }))
        .collect();

    let analysis = seo::analyze(
        &entry.title,
        &entry.slug,
        entry.content.as_deref().unwrap_or_default(),
        &EntrySeo::of(&entry),
    );

    let terms = terms::ids_of_entry(entry.id).await?;

    Ok(Json(
        json!({ "data": entry, "terms": terms, "field_groups": groups, "seo_analysis": analysis }),
    ))
}

/// The field groups a new entry of a type and template would get.
#[laravel::query]
pub struct Blueprint {
    post_type: String,
    template: Option<String>,
    parent: Option<u64>,
}

pub async fn blueprint(Query(blueprint): Query<Blueprint>) -> laravel::Result<Json<Value>> {
    let schema = Schema::load().await?;
    let location = Location {
        target: Target::Entry,
        post_type: Some(&blueprint.post_type),
        template: blueprint.template.as_deref(),
        parent_id: blueprint.parent,
        ..Location::default()
    };

    let groups: Vec<Value> = schema
        .groups_for(&location)
        .into_iter()
        .map(|group| json!({ "key": group.key, "title": group.title, "position": group.position, "fields": schema.resolve(&group.fields) }))
        .collect();

    Ok(Json(json!({ "field_groups": groups })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewEntry {
    #[validate(required, exists(PostType::slug))]
    post_type: String,
    #[validate(required, max_length(1024))]
    title: String,
    #[validate(max_length(200))]
    slug: Option<String>,
    #[validate(exists(Entry::id))]
    parent_id: Option<u64>,
    status: Option<EntryStatus>,
    content: Option<String>,
    excerpt: Option<String>,
    #[validate(exists(Media::id))]
    featured_media_id: Option<u64>,
    #[validate(max_length(120))]
    template: Option<String>,
    #[serde(default)]
    menu_order: i32,
    #[serde(default)]
    fields: Value,
    #[serde(default)]
    seo: Value,
    /// Term IDs by taxonomy, such as `{ "category": [3, 7] }`.
    #[serde(default)]
    terms: Value,
    published_at: Option<Timestamp>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewEntry>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let post_type = PostType::first_where(PostType::slug.eq(&input.post_type))
        .await?
        .or_abort(404)?;
    let parent = parent_for(&post_type, input.parent_id, None).await?;
    let status = permitted_status(&user, input.status.unwrap_or(EntryStatus::Draft)).await?;
    let (slug, path) = unique_slug(
        &post_type,
        input.slug.as_deref().unwrap_or(&input.title),
        parent.as_ref(),
        None,
    )
    .await?;

    let schema = Schema::load().await?;
    let location = Location {
        target: Target::Entry,
        post_type: Some(&post_type.slug),
        template: input.template.as_deref(),
        parent_id: parent.as_ref().map(|parent| parent.id),
        ..Location::default()
    };
    let mut errors = FieldErrors::default();
    let fields = Value::Object(fields::sanitize(
        &schema.fields_for(&location),
        &input.fields,
        "fields",
        &mut errors,
    ));
    reject_invalid_fields(errors)?;

    let (status, published_at) = schedule::settle(status, input.published_at);

    let entry = create!(Entry {
        post_type: &post_type.slug,
        parent_id: parent.map(|parent| parent.id),
        author_id: user.id,
        title: &input.title,
        slug,
        path,
        status,
        content: input.content.clone(),
        excerpt: input.excerpt.clone(),
        featured_media_id: input.featured_media_id,
        template: input.template.clone(),
        menu_order: input.menu_order,
        fields,
        seo: seo_value(&input.seo)?,
        published_at,
    })
    .await?;

    terms::sync(entry.id, &entry.post_type, &input.terms).await?;
    revisions::record(&entry, Some(user.id)).await?;

    content::changed("entry", "created", entry.id, Some(entry.path.clone())).await?;

    Ok((StatusCode::CREATED, Json(json!({ "data": entry }))))
}

/// Every field is optional: one that is left out keeps its current value.
#[laravel::input]
#[validate(authenticated)]
pub struct EditEntry {
    #[validate(required, max_length(1024))]
    title: Sometimes<String>,
    #[validate(required, max_length(200))]
    slug: Sometimes<String>,
    parent_id: Sometimes<Option<u64>>,
    status: Sometimes<EntryStatus>,
    content: Sometimes<Option<String>>,
    excerpt: Sometimes<Option<String>>,
    #[validate(exists(Media::id))]
    featured_media_id: Sometimes<Option<u64>>,
    #[validate(max_length(120))]
    template: Sometimes<Option<String>>,
    menu_order: Sometimes<i32>,
    fields: Sometimes<Value>,
    seo: Sometimes<Value>,
    terms: Sometimes<Value>,
    published_at: Sometimes<Option<Timestamp>>,
    #[validate(exists(User::id))]
    author_id: Sometimes<Option<u64>>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut entry: Entry,
    Valid(input): Valid<EditEntry>,
) -> laravel::Result<Json<Value>> {
    authorize_change(&user, &entry, "entries.edit_others").await?;

    let presenter = Presenter::load(true).await?;
    let post_type = presenter.post_types.get(&entry.post_type).cloned().or_abort(404)?;
    let previous_path = entry.path.clone();

    let parent_id = input.parent_id.present().copied().unwrap_or(entry.parent_id);
    let parent = parent_for(&post_type, parent_id, Some(&entry)).await?;
    let wanted_slug = input.slug.present().cloned().unwrap_or_else(|| entry.slug.clone());
    let (slug, path) = unique_slug(&post_type, &wanted_slug, parent.as_ref(), Some(entry.id)).await?;

    let current = entry.clone();
    let mut update = entry
        .update()
        .slug(slug)
        .path(path)
        .parent_id(parent.map(|parent| parent.id));

    if let Sometimes::Present(title) = &input.title {
        update = update.title(title);
    }
    if let Sometimes::Present(content) = &input.content {
        update = update.content(content.clone());
    }
    if let Sometimes::Present(excerpt) = &input.excerpt {
        update = update.excerpt(excerpt.clone());
    }
    if let Sometimes::Present(media) = input.featured_media_id {
        update = update.featured_media_id(media);
    }
    if let Sometimes::Present(template) = &input.template {
        update = update.template(template.clone());
    }
    if let Sometimes::Present(menu_order) = input.menu_order {
        update = update.menu_order(menu_order);
    }
    if let Sometimes::Present(seo) = &input.seo {
        update = update.seo(seo_value(seo)?);
    }
    if let Sometimes::Present(author_id) = input.author_id
        && author_id != current.author_id
    {
        access::authorize(&user, "entries.edit_others").await?;
        update = update.author_id(author_id);
    }
    let wanted_status = match input.status {
        Sometimes::Present(status) if status != current.status => permitted_status(&user, status).await?,
        _ => current.status,
    };
    let wanted_time = input.published_at.present().copied().unwrap_or(current.published_at);
    let (status, published_at) = schedule::settle(wanted_status, wanted_time);
    update = update.status(status).published_at(published_at);

    if let Sometimes::Present(values) = &input.fields {
        let template = input
            .template
            .present()
            .cloned()
            .unwrap_or_else(|| current.template.clone());
        let location = Location {
            template: template.as_deref(),
            parent_id,
            ..entry_location(&current, &presenter.general)
        };
        let mut errors = FieldErrors::default();
        let fields = fields::sanitize(&presenter.schema.fields_for(&location), values, "fields", &mut errors);
        reject_invalid_fields(errors)?;

        update = update.fields(Value::Object(fields));
    }

    update.await?;

    if let Sometimes::Present(submitted) = &input.terms {
        terms::sync(entry.id, &entry.post_type, submitted).await?;
    }
    if revisions::differs(&current, &entry) {
        revisions::record(&entry, Some(user.id)).await?;
    }

    if entry.path != previous_path {
        content::refresh_descendant_paths(&entry, &presenter.post_types).await?;
    }

    content::changed("entry", "updated", entry.id, Some(entry.path.clone())).await?;

    Ok(Json(json!({ "data": entry })))
}

#[laravel::query]
pub struct Removal {
    /// Deletes for good instead of moving to the trash.
    #[default]
    force: bool,
}

/// Moves an entry to the trash. An entry already there is deleted for good.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut entry: Entry,
    Query(removal): Query<Removal>,
) -> laravel::Result<NoContent> {
    authorize_change(&user, &entry, "entries.delete_others").await?;

    let (id, path) = (entry.id, entry.path.clone());

    if removal.force || entry.status == EntryStatus::Trash {
        entry.delete().await?;

        let mut general = General::read().await?;
        if general.front_page_id == Some(id) {
            general.front_page_id = None;
            crate::models::Setting::write(General::KEY, &general).await?;
        }

        content::changed("entry", "deleted", id, Some(path)).await?;
    } else {
        entry.update().status(EntryStatus::Trash).await?;

        content::changed("entry", "trashed", id, Some(path)).await?;
    }

    Ok(NoContent)
}

/// Authors may change their own entries. Changing someone else's takes `capability`.
pub(super) async fn authorize_change(user: &User, entry: &Entry, capability: &str) -> laravel::Result<()> {
    if entry.author_id == Some(user.id) {
        return Ok(());
    }

    access::authorize(user, capability).await
}

/// Without the right to publish, a request to publish becomes a request for review.
async fn permitted_status(user: &User, wanted: EntryStatus) -> laravel::Result<EntryStatus> {
    let publishes = matches!(
        wanted,
        EntryStatus::Published | EntryStatus::Private | EntryStatus::Scheduled
    );

    if publishes && !access::can(user, "entries.publish").await? {
        return Ok(EntryStatus::Pending);
    }

    Ok(wanted)
}

async fn parent_for(
    post_type: &PostType,
    parent_id: Option<u64>,
    entry: Option<&Entry>,
) -> laravel::Result<Option<Entry>> {
    let Some(parent_id) = parent_id.filter(|_| post_type.hierarchical) else {
        return Ok(None);
    };

    let parent = Entry::find(parent_id)
        .await?
        .filter(|parent| parent.post_type == post_type.slug);

    let Some(parent) = parent else {
        invalid!(parent_id => "The parent must be an entry of the same type.");
    };

    if let Some(entry) = entry {
        let mut ancestor = Some(parent.clone());
        let mut depth = 0;

        while let Some(current) = ancestor {
            if current.id == entry.id || depth > 50 {
                invalid!(parent_id => "An entry cannot be moved under itself.");
            }

            ancestor = match current.parent_id {
                Some(id) => Entry::find(id).await?,
                None => None,
            };
            depth += 1;
        }
    }

    Ok(Some(parent))
}

fn seo_value(submitted: &Value) -> laravel::Result<Value> {
    if submitted.is_null() {
        return Ok(json!({}));
    }

    let Ok(seo) = super::submitted::<EntrySeo>(submitted) else {
        invalid!(seo => "The SEO settings are not in the expected shape.");
    };

    Ok(serde_json::to_value(seo.cleaned())?)
}
