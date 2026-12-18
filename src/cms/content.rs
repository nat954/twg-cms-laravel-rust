//! Turns stored records into the JSON the API serves: entries with their
//! custom fields resolved, menus with their links, and options pages.

use std::collections::HashMap;

use laravel::http::client;
use laravel::model::update;
use laravel::prelude::*;
use laravel::{broadcast, storage, task};
use serde_json::{Map, Value, json};

use crate::cms::cache::ContentCache;
use crate::cms::fields::{self, FieldDefinition, References, Resolved};
use crate::cms::languages::Languages;
use crate::cms::live::LiveUpdates;
use crate::cms::location::{Location, Target};
use crate::cms::settings::{General, absolute_url};
use crate::cms::{forms, sites, terms};
use crate::config::cms::Cms;
use crate::models::{Entry, FieldGroup, Form, Media, Menu, MenuItem, OptionsPage, PostType, Taxonomy, User};

/// The active field groups, ready to answer which fields apply where.
pub struct Schema {
    groups: Vec<FieldGroup>,
    library: HashMap<String, Vec<FieldDefinition>>,
}

impl Schema {
    pub async fn load() -> laravel::Result<Self> {
        let groups = FieldGroup::query()
            .filter(FieldGroup::active.eq(true))
            .order_by(FieldGroup::menu_order)
            .order_by(FieldGroup::id)
            .get()
            .await?;

        let library = fields::clone_library(groups.iter().map(|group| (group.key.as_str(), group.fields.as_slice())));

        Ok(Self { groups, library })
    }

    pub fn groups_for(&self, location: &Location<'_>) -> Vec<&FieldGroup> {
        self.groups
            .iter()
            .filter(|group| location.matches(&group.location))
            .collect()
    }

    /// The fields to edit at a location, with clones replaced by what they point at.
    pub fn fields_for(&self, location: &Location<'_>) -> Vec<FieldDefinition> {
        self.select(location, false)
    }

    /// The fields the content API exposes at a location.
    pub fn api_fields_for(&self, location: &Location<'_>) -> Vec<FieldDefinition> {
        self.select(location, true)
    }

    pub fn resolve(&self, fields: &[FieldDefinition]) -> Vec<FieldDefinition> {
        fields::resolve_clones(fields, &self.library)
    }

    fn select(&self, location: &Location<'_>, api_only: bool) -> Vec<FieldDefinition> {
        self.groups_for(location)
            .into_iter()
            .filter(|group| !api_only || group.show_in_api)
            .flat_map(|group| self.resolve(&group.fields))
            .collect()
    }
}

pub fn entry_location<'a>(entry: &'a Entry, general: &General) -> Location<'a> {
    Location {
        target: Target::Entry,
        post_type: Some(&entry.post_type),
        template: entry.template.as_deref(),
        entry_id: Some(entry.id),
        parent_id: entry.parent_id,
        is_front_page: general.front_page_id == Some(entry.id),
        ..Location::default()
    }
}

/// Everything needed to present content, loaded once per response.
pub struct Presenter {
    pub schema: Schema,
    pub general: General,
    pub languages: Languages,
    /// The translation group of the front page, whose translations answer at `/{code}`.
    front_page_group: Option<u64>,
    pub post_types: HashMap<String, PostType>,
    pub taxonomies: HashMap<String, Taxonomy>,
    pub term_parents: terms::Parents,
    /// Whether drafts and private entries may appear in the output.
    pub include_private: bool,
}

impl Presenter {
    pub async fn load(include_private: bool) -> laravel::Result<Self> {
        let (schema, general, post_types, taxonomies) =
            task::try_join!(Schema::load(), General::read(), PostType::all(), Taxonomy::all())?;

        let languages = Languages::of(&general);
        let front_page_group = match general.front_page_id {
            Some(id) if languages.enabled() => Entry::find(id).await?.and_then(|entry| entry.translation_group),
            _ => None,
        };

        let taxonomies: HashMap<String, Taxonomy> = taxonomies
            .into_iter()
            .map(|taxonomy| (taxonomy.slug.clone(), taxonomy))
            .collect();
        let term_parents = terms::parents(&taxonomies).await?;

        Ok(Self {
            schema,
            general,
            languages,
            front_page_group,
            post_types: post_types
                .into_iter()
                .map(|post_type| (post_type.slug.clone(), post_type))
                .collect(),
            taxonomies,
            term_parents,
            include_private,
        })
    }

    pub async fn entries(&self, entries: &[Entry]) -> laravel::Result<Vec<Value>> {
        let fields: Vec<Vec<FieldDefinition>> = entries
            .iter()
            .map(|entry| self.schema.api_fields_for(&entry_location(entry, &self.general)))
            .collect();

        let mut references = References::default();

        for (entry, fields) in entries.iter().zip(&fields) {
            fields::collect_references(fields, &entry.fields, &mut references);
            references.media.extend(entry.featured_media_id);
            references.users.extend(entry.author_id);
        }

        let resolved = self.resolve(references).await?;
        let filed = terms::of_entries(&entries.iter().map(|entry| entry.id).collect::<Vec<_>>()).await?;
        let translations = self.translations(entries).await?;

        let presented = entries
            .iter()
            .zip(&fields)
            .map(|(entry, fields)| {
                let mut presented = json!({
                    "id": entry.id,
                    "type": entry.post_type,
                    "status": entry.status,
                    "title": entry.title,
                    "slug": entry.slug,
                    "path": self.public_path(entry),
                    "url": absolute_url(&self.public_path(entry)),
                    "parent_id": entry.parent_id,
                    "template": entry.template,
                    "menu_order": entry.menu_order,
                    "excerpt": entry.excerpt,
                    "content": entry.content,
                    "author": entry.author_id.and_then(|id| resolved.users.get(&id)),
                    "featured_media": entry.featured_media_id.and_then(|id| resolved.media.get(&id)),
                    "fields": fields::format(fields, &entry.fields, &resolved),
                    "terms": terms::grouped(filed.get(&entry.id).map(Vec::as_slice).unwrap_or_default(), self),
                    "published_at": entry.published_at,
                    "created_at": entry.created_at,
                    "updated_at": entry.updated_at,
                });

                if self.languages.enabled() {
                    presented["language"] = json!(self.languages.code_of(entry.language.as_deref()));
                    presented["translations"] = Value::Object(
                        entry
                            .translation_group
                            .and_then(|group| translations.get(&group))
                            .into_iter()
                            .flatten()
                            .filter(|sibling| sibling.id != entry.id)
                            .map(|sibling| {
                                (
                                    self.languages.code_of(sibling.language.as_deref()).to_owned(),
                                    self.entry_summary(sibling),
                                )
                            })
                            .collect(),
                    );
                }

                presented
            })
            .collect();

        Ok(presented)
    }

    pub async fn entry(&self, entry: &Entry) -> laravel::Result<Value> {
        let mut presented = self.entries(std::slice::from_ref(entry)).await?;

        Ok(presented.pop().unwrap_or(Value::Null))
    }

    /// The readable translations of the given entries, by translation group.
    async fn translations(&self, entries: &[Entry]) -> laravel::Result<HashMap<u64, Vec<Entry>>> {
        let mut translations: HashMap<u64, Vec<Entry>> = HashMap::new();
        let groups: Vec<u64> = entries.iter().filter_map(|entry| entry.translation_group).collect();

        if !self.languages.enabled() || groups.is_empty() {
            return Ok(translations);
        }

        for entry in Entry::query()
            .filter(Entry::translation_group.is_in(groups))
            .order_by(Entry::id)
            .get()
            .await?
        {
            if let Some(group) = entry.translation_group
                && (self.include_private || entry.is_live())
            {
                translations.entry(group).or_default().push(entry);
            }
        }

        Ok(translations)
    }

    /// The front page answers at `/`, wherever its own slug would put it, and
    /// its translations answer at `/{code}`.
    pub fn public_path(&self, entry: &Entry) -> String {
        if self.general.front_page_id == Some(entry.id) {
            return "/".to_owned();
        }

        if self.front_page_group.is_some() && entry.translation_group == self.front_page_group {
            return match self.languages.prefix(entry.language.as_deref()) {
                prefix if prefix.is_empty() => "/".to_owned(),
                prefix => prefix,
            };
        }

        entry.path.clone()
    }

    /// The translation of the front page in a language, when there is one.
    pub async fn front_page_in(&self, language: &str) -> laravel::Result<Option<Entry>> {
        let Some(group) = self.front_page_group else {
            return Ok(None);
        };

        Entry::query()
            .filter(Entry::translation_group.eq(group))
            .filter(Entry::language.eq(language))
            .first()
            .await
    }

    pub async fn menu(&self, menu: &Menu) -> laravel::Result<Value> {
        let location = Location {
            target: Target::MenuItem,
            menu: Some(&menu.slug),
            menu_location: menu.location.as_deref(),
            ..Location::default()
        };
        let item_fields = self.schema.api_fields_for(&location);
        let menu_fields = self.schema.api_fields_for(&Location {
            target: Target::Menu,
            ..location.clone()
        });

        let mut references = References::default();
        collect_menu_references(&menu.items, &item_fields, &mut references);
        fields::collect_references(&menu_fields, &menu.fields, &mut references);

        let resolved = self.resolve(references).await?;

        Ok(json!({
            "id": menu.id,
            "slug": menu.slug,
            "name": menu.name,
            "language": self.languages.enabled().then(|| self.languages.code_of(menu.language.as_deref())),
            "location": menu.location,
            "fields": fields::format(&menu_fields, &menu.fields, &resolved),
            "items": present_menu_items(&menu.items, &item_fields, &resolved),
        }))
    }

    pub async fn options(&self, page: &OptionsPage) -> laravel::Result<Map<String, Value>> {
        let location = Location {
            target: Target::OptionsPage,
            options_page: Some(&page.slug),
            ..Location::default()
        };
        let fields = self.schema.api_fields_for(&location);

        let mut references = References::default();
        fields::collect_references(&fields, &page.fields, &mut references);

        Ok(fields::format(&fields, &page.fields, &self.resolve(references).await?))
    }

    pub async fn user_fields(&self, user: &User) -> laravel::Result<Map<String, Value>> {
        let location = Location {
            target: Target::User,
            user_role: Some(&user.role),
            ..Location::default()
        };
        let fields = self.schema.api_fields_for(&location);

        let mut references = References::default();
        fields::collect_references(&fields, &user.fields, &mut references);

        Ok(fields::format(&fields, &user.fields, &self.resolve(references).await?))
    }

    pub async fn resolve(&self, references: References) -> laravel::Result<Resolved> {
        let mut resolved = Resolved::default();

        if !references.media.is_empty() {
            for media in Media::find_many(references.media).await? {
                resolved.media.insert(media.id, media_json(&media).await?);
            }
        }

        if !references.entries.is_empty() {
            for entry in Entry::find_many(references.entries).await? {
                if self.include_private || entry.is_live() {
                    resolved.entries.insert(entry.id, self.entry_summary(&entry));
                }
            }
        }

        if !references.users.is_empty() {
            for user in User::find_many(references.users).await? {
                resolved
                    .users
                    .insert(user.id, json!({ "id": user.id, "name": user.name }));
            }
        }

        if !references.forms.is_empty() {
            for form in Form::find_many(references.forms).await? {
                if form.active {
                    let entries = forms::entries_of(&form).await?;
                    resolved.forms.insert(form.id, forms::definition(&form, entries)?);
                }
            }
        }

        Ok(resolved)
    }

    pub fn entry_summary(&self, entry: &Entry) -> Value {
        let path = self.public_path(entry);

        json!({
            "id": entry.id,
            "type": entry.post_type,
            "title": entry.title,
            "slug": entry.slug,
            "url": absolute_url(&path),
            "path": path,
            "excerpt": entry.excerpt,
        })
    }
}

pub async fn media_json(media: &Media) -> laravel::Result<Value> {
    let disk = storage::disk(&media.disk)?;

    let mut sizes = Map::new();
    let mut widths = Vec::new();

    for (name, size) in media.sizes.iter() {
        let url = disk.url(&size.path).await?;

        if name != "thumbnail" {
            widths.push((size.width, url.clone()));
        }
        sizes.insert(
            name.clone(),
            json!({ "url": url, "width": size.width, "height": size.height }),
        );
    }

    let url = disk.url(&media.path).await?;

    // The original closes the list, so the browser can still pick it on the largest screens.
    widths.sort_by_key(|(width, _)| *width);
    let srcset = match media.width {
        Some(width) if !widths.is_empty() => {
            widths.push((u32::try_from(width).unwrap_or_default(), url.clone()));
            Some(
                widths
                    .iter()
                    .map(|(width, url)| format!("{url} {width}w"))
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        }
        _ => None,
    };

    Ok(json!({
        "id": media.id,
        "url": url,
        "filename": media.filename,
        "mime_type": media.mime_type,
        "size": media.size,
        "width": media.width,
        "height": media.height,
        "alt": media.alt,
        "title": media.title,
        "caption": media.caption,
        "sizes": sizes,
        "srcset": srcset,
    }))
}

fn collect_menu_references(items: &[MenuItem], fields: &[FieldDefinition], references: &mut References) {
    for item in items {
        references.entries.extend(item.entry_id);
        fields::collect_references(fields, &item.fields, references);
        collect_menu_references(&item.children, fields, references);
    }
}

/// Items that point at an entry take its title and URL. Items whose entry is
/// gone or not public are left out, along with their children.
fn present_menu_items(items: &[MenuItem], fields: &[FieldDefinition], resolved: &Resolved) -> Vec<Value> {
    items
        .iter()
        .filter_map(|item| {
            let entry = match item.entry_id {
                Some(id) => Some(resolved.entries.get(&id)?),
                None => None,
            };
            let path = entry
                .map(|entry| entry["path"].clone())
                .or_else(|| item.url.clone().map(Value::String));
            let url = path.as_ref().and_then(Value::as_str).map(|path| {
                if path.starts_with('/') {
                    absolute_url(path)
                } else {
                    path.to_owned()
                }
            });

            Some(json!({
                "id": item.id,
                "label": item.label.clone().map(Value::String).or_else(|| entry.map(|entry| entry["title"].clone())),
                "path": path,
                "url": url,
                "target": item.target,
                "rel": item.rel,
                "css_class": item.css_class,
                "entry": entry.map(|entry| json!({ "id": entry["id"], "type": entry["type"] })),
                "fields": fields::format(fields, &item.fields, resolved),
                "children": present_menu_items(&item.children, fields, resolved),
            }))
        })
        .collect()
}

/// A path with one leading slash and no trailing slash, as entries store it.
pub fn normalize_path(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let segments: Vec<&str> = path.split('/').filter(|segment| !segment.is_empty()).collect();

    format!("/{}", segments.join("/"))
}

/// `prefix` is the entry's language prefix: nothing, or `/{code}`. A child
/// takes its place from its parent's path, which already carries one.
pub fn path_for(post_type: &PostType, slug: &str, parent: Option<&Entry>, prefix: &str) -> String {
    match parent {
        Some(parent) if post_type.hierarchical => format!("{}/{slug}", parent.path.trim_end_matches('/')),
        _ => format!("{prefix}{}/{slug}", post_type.base_path()),
    }
}

/// Picks a slug whose path no other entry uses, adding `-2`, `-3`, ... when needed.
pub async fn unique_slug(
    post_type: &PostType,
    wanted: &str,
    parent: Option<&Entry>,
    prefix: &str,
    ignoring: Option<u64>,
) -> laravel::Result<(String, String)> {
    let base = match wanted.ascii().slug() {
        slug if slug.is_empty() => "untitled".to_owned(),
        slug => slug,
    };

    for attempt in 1u32.. {
        let slug = if attempt == 1 {
            base.clone()
        } else {
            format!("{base}-{attempt}")
        };
        let path = path_for(post_type, &slug, parent, prefix);

        let taken = Entry::query()
            .filter(Entry::path.eq(&path))
            .filter(Entry::id.ne(ignoring.unwrap_or_default()))
            .exists()
            .await?;

        if !taken {
            return Ok((slug, path));
        }
    }

    unreachable!("a free slug is always found")
}

/// After an entry moves, its descendants' paths move with it.
pub async fn refresh_descendant_paths(parent: &Entry, post_types: &HashMap<String, PostType>) -> laravel::Result<()> {
    let mut parents = vec![parent.clone()];

    while let Some(parent) = parents.pop() {
        for mut child in Entry::query().filter(Entry::parent_id.eq(parent.id)).get().await? {
            let Some(post_type) = post_types.get(&child.post_type) else {
                continue;
            };

            let path = path_for(post_type, &child.slug, Some(&parent), "");

            if path != child.path {
                update!(child { path }).await?;
            }

            parents.push(child);
        }
    }

    Ok(())
}

/// Call after any write that changes what the content API serves. Empties the
/// response cache, tells frontends listening on the event stream (and the `cms`
/// WebSocket channel when that is on), and pings the revalidation webhook.
pub async fn changed(kind: &'static str, action: &'static str, id: u64, path: Option<String>) -> laravel::Result<()> {
    laravel::resolve::<ContentCache>().await?.flush();

    let mut payload = json!({ "kind": kind, "action": action, "id": id, "path": path });
    if !sites::is_primary() {
        payload["site"] = json!(sites::current());
    }

    laravel::resolve::<LiveUpdates>().await?.publish(payload.clone());

    let config = laravel::config().section::<Cms>().clone();

    if config.broadcast {
        broadcast::public("cms")
            .send("content.changed", payload.clone())
            .await?;
    }

    if let Some(webhook) = config.revalidate_webhook {
        task::background(async move {
            let mut request = client::post(&webhook).json(payload);

            if let Some(secret) = &config.revalidate_secret {
                request = request.token(secret);
            }

            request.ensure_successful().await?;

            Ok(())
        })?;
    }

    Ok(())
}
