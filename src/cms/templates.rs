//! Site templates: everything a new site starts with, in one JSON document.
//! A template creates post types, taxonomies and their terms, field groups,
//! options pages with their values, forms, media, entries with their custom
//! fields and SEO, menus, redirects, and the general and SEO settings.
//!
//! Applying a template only adds what is missing. A record that already exists
//! (matched by slug, key, path or filename) is left as it is, so applying the
//! same template twice changes nothing.
//!
//! Values that point at other records name them instead of using IDs, because
//! IDs differ from site to site: `{"$entry": "/path"}`, `{"$form": "slug"}` and
//! `{"$media": "key"}`.

use std::collections::HashMap;
use std::sync::LazyLock;

use laravel::model::{create, update};
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cms::content::{self, Schema, path_for};
use crate::cms::fields::{self, FieldDefinition, FieldErrors};
use crate::cms::forms;
use crate::cms::library::{self, Details};
use crate::cms::location::{Location, LocationRules, Target};
use crate::cms::seo::SeoSettings;
use crate::cms::settings::{General, MenuLocation};
use crate::cms::{revisions, schedule, terms};
use crate::models::{
    Entry, EntryStatus, FieldGroup, Form, Media, Menu, MenuItem, OptionsPage, PostType, Redirect, Setting, Taxonomy,
    Term,
};

struct Bundled {
    slug: &'static str,
    document: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

const BUNDLED: &[Bundled] = &[Bundled {
    slug: "priority-plumbing",
    document: include_str!("../../database/templates/priority-plumbing/template.json"),
    files: &[
        (
            "logo.webp",
            include_bytes!("../../database/templates/priority-plumbing/logo.webp"),
        ),
        (
            "logo-badge.webp",
            include_bytes!("../../database/templates/priority-plumbing/logo-badge.webp"),
        ),
    ],
}];

static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(|| {
    BUNDLED
        .iter()
        .map(|bundled| {
            let blueprint = serde_json::from_str(bundled.document)
                .unwrap_or_else(|error| panic!("the {} site template is not valid: {error}", bundled.slug));

            Template {
                slug: bundled.slug,
                blueprint,
                files: bundled.files,
            }
        })
        .collect()
});

pub struct Template {
    pub slug: &'static str,
    pub blueprint: Blueprint,
    files: &'static [(&'static str, &'static [u8])],
}

impl Template {
    /// What the template holds, for choosing one.
    pub fn summary(&self) -> Value {
        let blueprint = &self.blueprint;
        let count = |post_type: &str| {
            blueprint
                .entries
                .iter()
                .filter(|entry| entry.post_type == post_type)
                .count()
        };
        let post_types: Vec<Value> = std::iter::once(json!({ "name": "Pages", "count": count("page") }))
            .chain(
                blueprint
                    .post_types
                    .iter()
                    .map(|post_type| json!({ "name": post_type.name, "count": count(&post_type.slug) })),
            )
            .collect();

        json!({
            "slug": self.slug,
            "name": blueprint.name,
            "description": blueprint.description,
            "post_types": post_types,
            "taxonomies": blueprint.taxonomies.len(),
            "field_groups": blueprint.field_groups.len(),
            "options_pages": blueprint.options_pages.iter().map(|page| &page.title).collect::<Vec<_>>(),
            "forms": blueprint.forms.iter().filter_map(|form| form.get("title")).collect::<Vec<_>>(),
            "menus": blueprint.menus.iter().map(|menu| &menu.name).collect::<Vec<_>>(),
        })
    }

    fn file(&self, name: &str) -> Option<&'static [u8]> {
        self.files
            .iter()
            .find(|(file, _)| *file == name)
            .map(|(_, contents)| *contents)
    }
}

pub fn all() -> &'static [Template] {
    &TEMPLATES
}

pub fn find(slug: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.slug == slug)
}

#[derive(Deserialize)]
pub struct Blueprint {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Merged over the site's general settings.
    #[serde(default)]
    general: Value,
    /// Merged over the site's SEO settings.
    #[serde(default)]
    seo: Value,
    #[serde(default)]
    media: Vec<MediaBlueprint>,
    #[serde(default)]
    post_types: Vec<PostTypeBlueprint>,
    #[serde(default)]
    taxonomies: Vec<TaxonomyBlueprint>,
    /// In ACF's JSON export format.
    #[serde(default)]
    field_groups: Vec<FieldGroupBlueprint>,
    #[serde(default)]
    options_pages: Vec<OptionsPageBlueprint>,
    /// In the shape the forms API takes.
    #[serde(default)]
    forms: Vec<Value>,
    #[serde(default)]
    entries: Vec<EntryBlueprint>,
    #[serde(default)]
    menus: Vec<MenuBlueprint>,
    #[serde(default)]
    redirects: Vec<RedirectBlueprint>,
}

#[derive(Deserialize)]
struct MediaBlueprint {
    key: String,
    file: String,
    title: Option<String>,
    alt: Option<String>,
}

#[derive(Deserialize)]
struct PostTypeBlueprint {
    slug: String,
    name: String,
    singular_name: String,
    description: Option<String>,
    icon: Option<String>,
    rewrite_slug: Option<String>,
    #[serde(default)]
    hierarchical: bool,
    #[serde(default)]
    has_archive: bool,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    supports: Vec<String>,
    #[serde(default)]
    menu_position: i32,
}

#[derive(Deserialize)]
struct TaxonomyBlueprint {
    slug: String,
    name: String,
    singular_name: String,
    description: Option<String>,
    permalink: Option<String>,
    #[serde(default)]
    hierarchical: bool,
    #[serde(default)]
    is_public: bool,
    #[serde(default)]
    has_pages: bool,
    #[serde(default)]
    post_types: Vec<String>,
    #[serde(default)]
    menu_position: i32,
    #[serde(default)]
    terms: Vec<TermBlueprint>,
}

#[derive(Deserialize)]
struct TermBlueprint {
    name: String,
    slug: String,
    description: Option<String>,
}

#[derive(Deserialize)]
struct FieldGroupBlueprint {
    key: String,
    title: String,
    description: Option<String>,
    #[serde(default)]
    fields: Vec<FieldDefinition>,
    #[serde(default)]
    location: LocationRules,
    #[serde(default)]
    menu_order: i32,
    #[serde(default = "normal")]
    position: String,
    #[serde(default = "yes")]
    show_in_rest: bool,
}

fn normal() -> String {
    "normal".to_owned()
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct OptionsPageBlueprint {
    slug: String,
    title: String,
    menu_title: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    menu_position: i32,
    #[serde(default)]
    values: Value,
}

#[derive(Deserialize)]
struct EntryBlueprint {
    post_type: String,
    title: String,
    slug: String,
    excerpt: Option<String>,
    template: Option<String>,
    #[serde(default)]
    menu_order: i32,
    #[serde(default)]
    fields: Value,
    #[serde(default)]
    seo: Value,
    /// Term slugs by taxonomy, such as `{ "service_group": ["drainage"] }`.
    #[serde(default)]
    terms: HashMap<String, Vec<String>>,
    #[serde(default)]
    front_page: bool,
}

#[derive(Deserialize)]
struct MenuBlueprint {
    slug: String,
    name: String,
    location: Option<String>,
    #[serde(default)]
    items: Vec<MenuItemBlueprint>,
}

#[derive(Deserialize)]
struct MenuItemBlueprint {
    label: String,
    /// The path of the entry the item links to.
    entry: Option<String>,
    url: Option<String>,
    #[serde(default)]
    children: Vec<MenuItemBlueprint>,
}

#[derive(Deserialize)]
struct RedirectBlueprint {
    source: String,
    destination: String,
    #[serde(default = "permanent")]
    status_code: i32,
}

fn permanent() -> i32 {
    301
}

/// How many records of each kind applying a template added. Records that
/// already existed are not counted.
#[derive(Debug, Default, Serialize)]
pub struct Applied {
    pub media: usize,
    pub post_types: usize,
    pub taxonomies: usize,
    pub terms: usize,
    pub field_groups: usize,
    pub options_pages: usize,
    pub forms: usize,
    pub entries: usize,
    pub menus: usize,
    pub redirects: usize,
}

/// The IDs that `$entry`, `$form` and `$media` references stand for.
#[derive(Default)]
struct Known {
    entries: HashMap<String, u64>,
    forms: HashMap<String, u64>,
    media: HashMap<String, u64>,
}

impl Known {
    /// Swaps every reference in `value` for the ID it names. A reference to
    /// something that does not exist becomes `null`.
    fn resolve(&self, value: &Value) -> Value {
        match value {
            Value::Object(object) if object.len() == 1 => {
                let (kind, name) = object.iter().next().expect("one key");
                let found = match (kind.as_str(), name.as_str()) {
                    ("$entry", Some(path)) => Some(self.entries.get(path)),
                    ("$form", Some(slug)) => Some(self.forms.get(slug)),
                    ("$media", Some(key)) => Some(self.media.get(key)),
                    _ => None,
                };

                match found {
                    Some(id) => id.map_or(Value::Null, |id| json!(id)),
                    None => Value::Object(self.resolve_each(object)),
                }
            }
            Value::Object(object) => Value::Object(self.resolve_each(object)),
            Value::Array(values) => Value::Array(
                values
                    .iter()
                    .map(|value| self.resolve(value))
                    .filter(|value| !value.is_null())
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    fn resolve_each(&self, object: &Map<String, Value>) -> Map<String, Value> {
        object
            .iter()
            .map(|(key, value)| (key.clone(), self.resolve(value)))
            .collect()
    }
}

/// Adds what the template holds to the current site. `author` owns the
/// entries and media it creates.
pub async fn apply(template: &Template, author: u64) -> laravel::Result<Applied> {
    Box::pin(apply_blueprint(template, author)).await
}

async fn apply_blueprint(template: &Template, author: u64) -> laravel::Result<Applied> {
    let blueprint = &template.blueprint;
    let mut applied = Applied::default();
    let mut known = Known::default();

    for media in &blueprint.media {
        known.media.insert(
            media.key.clone(),
            add_media(template, media, author, &mut applied).await?,
        );
    }

    for post_type in &blueprint.post_types {
        add_post_type(post_type, &mut applied).await?;
    }

    for taxonomy in &blueprint.taxonomies {
        add_taxonomy(taxonomy, &mut applied).await?;
    }

    for group in &blueprint.field_groups {
        add_field_group(group, &mut applied).await?;
    }

    for form in &blueprint.forms {
        let slug = form.get("slug").and_then(Value::as_str).unwrap_or_default();
        let id = match Form::first_where(Form::slug.eq(slug)).await? {
            Some(existing) => existing.id,
            None => {
                applied.forms += 1;
                forms::create(form).await?.id
            }
        };

        known.forms.insert(slug.to_owned(), id);
    }

    let created = add_entries(blueprint, author, &mut known, &mut applied).await?;

    let schema = Schema::load().await?;
    let general = General::read().await?;
    let mut errors = FieldErrors::default();

    for (mut entry, plan) in created {
        let location = content::entry_location(&entry, &general);
        let fields = Value::Object(fields::sanitize(
            &schema.fields_for(&location),
            &known.resolve(&plan.fields),
            &format!("entries.{}.fields", entry.path),
            &mut errors,
        ));

        update!(entry { fields }).await?;
        revisions::record(&entry, Some(author)).await?;
    }

    for page in &blueprint.options_pages {
        add_options_page(page, &schema, &known, &mut errors, &mut applied).await?;
    }

    for menu in &blueprint.menus {
        add_menu(menu, &known, &mut applied).await?;
    }

    for redirect in &blueprint.redirects {
        if !Redirect::query()
            .filter(Redirect::source.eq(&redirect.source))
            .exists()
            .await?
        {
            create!(Redirect {
                source: &redirect.source,
                destination: &redirect.destination,
                status_code: redirect.status_code,
                active: true,
            })
            .await?;
            applied.redirects += 1;
        }
    }

    write_settings(blueprint, &known).await?;

    if !errors.is_empty() {
        let mut invalid = InvalidInput::new();
        for (path, message) in errors.0 {
            invalid.add(path, message);
        }

        return Err(invalid.into());
    }

    content::changed("template", "applied", 0, None).await?;

    Ok(applied)
}

async fn add_media(
    template: &Template,
    media: &MediaBlueprint,
    author: u64,
    applied: &mut Applied,
) -> laravel::Result<u64> {
    if let Some(existing) = Media::first_where(Media::filename.eq(&media.file)).await? {
        return Ok(existing.id);
    }

    let Some(contents) = template.file(&media.file) else {
        return Err(laravel::Error::msg(format!(
            "The {} template has no file named {}.",
            template.slug, media.file
        )));
    };

    let added = library::add(
        contents.to_vec(),
        Details {
            filename: media.file.clone(),
            alt: media.alt.clone(),
            title: media.title.clone(),
            uploaded_by: author,
        },
    )
    .await?
    .map_err(laravel::Error::msg)?;

    applied.media += 1;

    Ok(added.id)
}

async fn add_post_type(post_type: &PostTypeBlueprint, applied: &mut Applied) -> laravel::Result<()> {
    if PostType::query()
        .filter(PostType::slug.eq(&post_type.slug))
        .exists()
        .await?
    {
        return Ok(());
    }

    create!(PostType {
        slug: &post_type.slug,
        name: &post_type.name,
        singular_name: &post_type.singular_name,
        description: post_type.description.clone(),
        icon: post_type.icon.clone(),
        rewrite_slug: post_type.rewrite_slug.clone(),
        hierarchical: post_type.hierarchical,
        has_archive: post_type.has_archive,
        is_public: post_type.is_public,
        supports: post_type.supports.clone(),
        menu_position: post_type.menu_position,
    })
    .await?;
    applied.post_types += 1;

    Ok(())
}

async fn add_taxonomy(taxonomy: &TaxonomyBlueprint, applied: &mut Applied) -> laravel::Result<()> {
    if !Taxonomy::query()
        .filter(Taxonomy::slug.eq(&taxonomy.slug))
        .exists()
        .await?
    {
        create!(Taxonomy {
            slug: &taxonomy.slug,
            name: &taxonomy.name,
            singular_name: &taxonomy.singular_name,
            description: taxonomy.description.clone(),
            permalink: taxonomy.permalink.clone(),
            hierarchical: taxonomy.hierarchical,
            is_public: taxonomy.is_public,
            has_pages: taxonomy.has_pages,
            post_types: taxonomy.post_types.clone(),
            menu_position: taxonomy.menu_position,
        })
        .await?;
        applied.taxonomies += 1;
    }

    for term in &taxonomy.terms {
        let exists = Term::query()
            .filter(Term::taxonomy.eq(&taxonomy.slug))
            .filter(Term::slug.eq(&term.slug))
            .exists()
            .await?;

        if !exists {
            create!(Term {
                taxonomy: &taxonomy.slug,
                name: &term.name,
                slug: &term.slug,
                description: term.description.clone(),
                fields: json!({}),
            })
            .await?;
            applied.terms += 1;
        }
    }

    Ok(())
}

async fn add_field_group(group: &FieldGroupBlueprint, applied: &mut Applied) -> laravel::Result<()> {
    if FieldGroup::query()
        .filter(FieldGroup::key.eq(&group.key))
        .exists()
        .await?
    {
        return Ok(());
    }

    create!(FieldGroup {
        key: &group.key,
        title: &group.title,
        description: group.description.clone(),
        fields: group.fields.clone(),
        location: group.location.clone(),
        menu_order: group.menu_order,
        position: &group.position,
        active: true,
        show_in_api: group.show_in_rest,
    })
    .await?;
    applied.field_groups += 1;

    Ok(())
}

/// Creates the entries the site does not have yet, without their custom
/// fields, so that fields can then point at any of them. Returns the new
/// entries with what their fields should become.
async fn add_entries<'a>(
    blueprint: &'a Blueprint,
    author: u64,
    known: &mut Known,
    applied: &mut Applied,
) -> laravel::Result<Vec<(Entry, &'a EntryBlueprint)>> {
    let post_types: HashMap<String, PostType> = PostType::query()
        .get()
        .await?
        .into_iter()
        .map(|post_type| (post_type.slug.clone(), post_type))
        .collect();
    let mut created = Vec::new();
    let mut front_page = None;

    for plan in &blueprint.entries {
        let Some(post_type) = post_types.get(&plan.post_type) else {
            return Err(laravel::Error::msg(format!(
                "The template's entry {} needs the post type {}.",
                plan.slug, plan.post_type
            )));
        };
        let path = path_for(post_type, &plan.slug, None, "");

        let entry = match Entry::first_where(Entry::path.eq(&path)).await? {
            Some(existing) => existing,
            None => {
                let entry = create_entry(post_type, plan, path.clone(), author).await?;
                applied.entries += 1;
                created.push((entry.clone(), plan));
                entry
            }
        };

        if plan.front_page {
            front_page = Some(entry.id);
        }
        known.entries.insert(path, entry.id);
    }

    if let Some(front_page) = front_page {
        let mut general = General::read().await?;

        if general.front_page_id.is_none() {
            general.front_page_id = Some(front_page);
            Setting::write(General::KEY, &general).await?;
        }
    }

    Ok(created)
}

async fn create_entry(
    post_type: &PostType,
    plan: &EntryBlueprint,
    path: String,
    author: u64,
) -> laravel::Result<Entry> {
    let (status, published_at) = schedule::settle(EntryStatus::Published, None);

    let entry = create!(Entry {
        post_type: &post_type.slug,
        author_id: author,
        title: &plan.title,
        slug: &plan.slug,
        path,
        status,
        excerpt: plan.excerpt.clone(),
        template: plan.template.clone(),
        menu_order: plan.menu_order,
        fields: json!({}),
        seo: plan.seo.clone(),
        published_at,
    })
    .await?;

    let mut term_ids = Map::new();
    for (taxonomy, slugs) in &plan.terms {
        let ids: Vec<u64> = Term::query()
            .filter(Term::taxonomy.eq(taxonomy))
            .filter(Term::slug.is_in(slugs.clone()))
            .get()
            .await?
            .into_iter()
            .map(|term| term.id)
            .collect();

        term_ids.insert(taxonomy.clone(), json!(ids));
    }
    terms::sync(entry.id, &entry.post_type, &Value::Object(term_ids)).await?;

    Ok(entry)
}

async fn add_options_page(
    page: &OptionsPageBlueprint,
    schema: &Schema,
    known: &Known,
    errors: &mut FieldErrors,
    applied: &mut Applied,
) -> laravel::Result<()> {
    let mut stored = match OptionsPage::first_where(OptionsPage::slug.eq(&page.slug)).await? {
        Some(existing) => existing,
        None => {
            applied.options_pages += 1;
            create!(OptionsPage {
                slug: &page.slug,
                title: &page.title,
                menu_title: page.menu_title.clone(),
                icon: page.icon.clone(),
                capability: "options.manage",
                menu_position: page.menu_position,
                show_in_api: true,
                fields: json!({}),
            })
            .await?
        }
    };

    let has_values = stored.fields.as_object().is_some_and(|values| !values.is_empty());
    if has_values || page.values.is_null() {
        return Ok(());
    }

    let location = Location {
        target: Target::OptionsPage,
        options_page: Some(&page.slug),
        ..Location::default()
    };
    let fields = Value::Object(fields::sanitize(
        &schema.fields_for(&location),
        &known.resolve(&page.values),
        &format!("options_pages.{}", page.slug),
        errors,
    ));

    update!(stored { fields }).await?;

    Ok(())
}

async fn add_menu(menu: &MenuBlueprint, known: &Known, applied: &mut Applied) -> laravel::Result<()> {
    if Menu::query().filter(Menu::slug.eq(&menu.slug)).exists().await? {
        return Ok(());
    }

    let location_taken = match &menu.location {
        Some(location) => Menu::query().filter(Menu::location.eq(location)).exists().await?,
        None => false,
    };

    create!(Menu {
        slug: &menu.slug,
        name: &menu.name,
        location: menu.location.clone().filter(|_| !location_taken),
        items: menu_items(&menu.items, known),
        fields: json!({}),
    })
    .await?;
    applied.menus += 1;

    Ok(())
}

fn menu_items(items: &[MenuItemBlueprint], known: &Known) -> Vec<MenuItem> {
    items
        .iter()
        .map(|item| {
            let entry_id = item.entry.as_ref().and_then(|path| known.entries.get(path)).copied();

            MenuItem {
                id: laravel::str::random(10).to_lowercase(),
                label: Some(item.label.clone()),
                entry_id,
                url: item
                    .url
                    .clone()
                    .or_else(|| item.entry.clone().filter(|_| entry_id.is_none())),
                children: menu_items(&item.children, known),
                ..MenuItem::default()
            }
        })
        .collect()
}

/// Merges the template's general and SEO settings over the site's own. Menu
/// locations are added to the site's rather than replacing them.
async fn write_settings(blueprint: &Blueprint, known: &Known) -> laravel::Result<()> {
    if let Value::Object(wanted) = &blueprint.general {
        let current = General::read().await?;
        let mut merged = serde_json::to_value(&current)?;
        let mut wanted = wanted.clone();
        let locations = wanted.remove("menu_locations");

        merge(&mut merged, &Value::Object(wanted));
        let mut general: General = serde_json::from_value(merged)?;

        let locations: Vec<MenuLocation> = locations.map(serde_json::from_value).transpose()?.unwrap_or_default();
        for location in locations {
            match general
                .menu_locations
                .iter_mut()
                .find(|known| known.slug == location.slug)
            {
                Some(existing) => existing.name = location.name,
                None => general.menu_locations.push(location),
            }
        }

        Setting::write(General::KEY, &general).await?;
    }

    if blueprint.seo.is_object() {
        let current: SeoSettings = Setting::read(SeoSettings::KEY).await?;
        let mut merged = serde_json::to_value(&current)?;

        merge(&mut merged, &known.resolve(&blueprint.seo));
        let settings: SeoSettings = serde_json::from_value(merged)?;

        Setting::write(SeoSettings::KEY, &settings).await?;
    }

    Ok(())
}

fn merge(target: &mut Value, overlay: &Value) {
    match (target, overlay) {
        (Value::Object(target), Value::Object(overlay)) => {
            for (key, value) in overlay {
                merge(target.entry(key.clone()).or_insert(Value::Null), value);
            }
        }
        (target, overlay) => *target = overlay.clone(),
    }
}
