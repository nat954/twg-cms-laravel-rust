//! The tools an AI can use on the site. Each one is a management API route,
//! so the assistant on the dashboard and AI tools connected over MCP can do
//! what the admin screens do, under the same validation and capabilities.

use laravel::http::Method;
use serde_json::{Map, Value, json};

use crate::cms::access;
use crate::http::middleware::ManagementApi;
use crate::models::User;

/// Longer results are cut, so one large listing cannot crowd out a conversation.
const LONGEST_RESULT: usize = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Reads,
    Writes,
    /// Removes something for good, so the assistant asks before it goes ahead.
    Deletes,
}

pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub effect: Effect,
    method: &'static str,
    path: &'static str,
    /// The capability without which the tool is not offered. The route itself has the final say.
    needs: &'static str,
    input: fn() -> Value,
}

pub struct Outcome {
    pub failed: bool,
    pub content: String,
}

impl Outcome {
    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            failed: true,
            content: message.into(),
        }
    }
}

impl Tool {
    pub fn input_schema(&self) -> Value {
        (self.input)()
    }

    pub async fn run(&self, api: &ManagementApi, user: &User, arguments: &Value) -> laravel::Result<Outcome> {
        let mut arguments = arguments.as_object().cloned().unwrap_or_default();

        let path = match self.address(&mut arguments) {
            Ok(path) => path,
            Err(missing) => return Ok(Outcome::failure(format!("`{missing}` is required."))),
        };
        let method = Method::from_bytes(self.method.as_bytes()).unwrap_or(Method::GET);

        let (status, payload) = if method == Method::GET || method == Method::DELETE {
            api.send(user, method, &format!("{path}{}", query(&arguments)), None)
                .await?
        } else {
            api.send(user, method, &path, Some(&Value::Object(arguments))).await?
        };

        let content = match payload {
            Value::Null if status.is_success() => "Done.".to_owned(),
            Value::Null => format!("The request failed with status {}.", status.as_u16()),
            Value::String(text) => text,
            other => other.to_string(),
        };

        Ok(Outcome {
            failed: !status.is_success(),
            content: shortened(content),
        })
    }

    /// Fills the path's `{placeholders}` from the arguments, which it takes them out of.
    fn address(&self, arguments: &mut Map<String, Value>) -> Result<String, String> {
        let mut path = String::new();

        for segment in self.path.split('/').skip(1) {
            path.push('/');

            match segment.strip_prefix('{').and_then(|name| name.strip_suffix('}')) {
                Some(name) => {
                    let value = match arguments.remove(name) {
                        Some(Value::String(text)) if !text.is_empty() => text,
                        Some(Value::Number(number)) => number.to_string(),
                        _ => return Err(name.to_owned()),
                    };

                    path.push_str(&encoded(&value));
                }
                None => path.push_str(segment),
            }
        }

        Ok(path)
    }
}

pub fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

/// The tools `user`'s role lets them use.
pub async fn available_to(user: &User) -> laravel::Result<Vec<&'static Tool>> {
    let mut available = Vec::new();

    for tool in TOOLS {
        if access::can(user, tool.needs).await? {
            available.push(tool);
        }
    }

    Ok(available)
}

fn query(arguments: &Map<String, Value>) -> String {
    let pairs: Vec<String> = arguments
        .iter()
        .filter_map(|(name, value)| {
            let value = match value {
                Value::Null => return None,
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };

            Some(format!("{}={}", encoded(name), encoded(&value)))
        })
        .collect();

    if pairs.is_empty() {
        String::new()
    } else {
        format!("?{}", pairs.join("&"))
    }
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn shortened(content: String) -> String {
    if content.len() <= LONGEST_RESULT {
        return content;
    }

    let mut end = LONGEST_RESULT;
    while !content.is_char_boundary(end) {
        end -= 1;
    }

    format!(
        "{}\n\n[The result was cut at {LONGEST_RESULT} of {} characters. Ask for less at a time: a smaller `per_page`, a `search`, or one record.]",
        &content[..end],
        content.len()
    )
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

fn nothing() -> Value {
    object(json!({}), &[])
}

fn text(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn number(description: &str) -> Value {
    json!({ "type": "integer", "description": description })
}

fn flag(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}

fn texts(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": description })
}

fn structure(description: &str) -> Value {
    json!({ "type": "object", "description": description })
}

fn id_only() -> Value {
    object(json!({ "id": number("The record's ID.") }), &["id"])
}

fn slug_only() -> Value {
    object(json!({ "slug": text("The record's slug.") }), &["slug"])
}

fn paging() -> Map<String, Value> {
    let Value::Object(paging) = json!({
        "search": text("Only records matching this text."),
        "page": number("The page of results, from 1."),
        "per_page": number("Results per page, up to 200. Defaults to 20."),
    }) else {
        unreachable!()
    };

    paging
}

fn with_paging(properties: Value) -> Value {
    let mut all = paging();
    all.extend(properties.as_object().cloned().unwrap_or_default());

    object(Value::Object(all), &[])
}

const ENTRY_FIELDS: &str =
    "Custom field values by field name. Call `get_entry_blueprint` for the fields this kind of entry takes.";
const ENTRY_SEO: &str = "SEO overrides: title, description, focus_keyword, canonical, robots (list of noindex, nofollow, ...), og_title, og_description, og_image (media ID), schema_type.";
const STATUSES: &str = "One of draft, pending, published, scheduled, private, trash.";

fn entry_properties() -> Value {
    json!({
        "title": text("The entry's title."),
        "slug": text("The URL slug. Made from the title when left out."),
        "status": text(STATUSES),
        "excerpt": text("A short summary."),
        "parent_id": number("The parent entry, for hierarchical post types."),
        "featured_media_id": number("The featured image's media ID."),
        "template": text("The page template's name."),
        "menu_order": number("The position among sibling entries."),
        "fields": structure(ENTRY_FIELDS),
        "seo": structure(ENTRY_SEO),
        "terms": structure("Term IDs by taxonomy slug, such as {\"category\": [3, 7]}."),
        "published_at": text("When the entry is or was published, as an ISO 8601 time. A future time with status `scheduled` publishes it then."),
        "language": text("The language code, on sites with several languages."),
    })
}

fn merged(base: Value, extra: Value) -> Value {
    let mut all = base.as_object().cloned().unwrap_or_default();
    all.extend(extra.as_object().cloned().unwrap_or_default());

    Value::Object(all)
}

fn post_type_properties() -> Value {
    json!({
        "name": text("The plural name, such as `Projects`."),
        "singular_name": text("The singular name, such as `Project`."),
        "description": text("What the post type is for."),
        "icon": text("An icon name for the admin menu."),
        "rewrite_slug": text("The URL base for its entries, such as `projects`."),
        "hierarchical": flag("Whether entries can have parents, like pages."),
        "has_archive": flag("Whether the type has an archive page."),
        "is_public": flag("Whether its entries are served by the content API."),
        "supports": texts("Editor features: any of title, excerpt, thumbnail, page-attributes, revisions."),
        "menu_position": number("The position in the admin menu."),
    })
}

fn taxonomy_properties() -> Value {
    json!({
        "name": text("The plural name, such as `Topics`."),
        "singular_name": text("The singular name, such as `Topic`."),
        "description": text("What the taxonomy is for."),
        "permalink": text("The URL pattern for term pages, ending in `{term}`, such as `/topics/{parents}/{term}`."),
        "hierarchical": flag("Whether terms can have parents, like categories."),
        "is_public": flag("Whether its terms are served by the content API."),
        "has_pages": flag("Whether terms have public pages of their own."),
        "post_types": texts("The slugs of the post types whose entries can be filed under it."),
        "menu_position": number("The position in the admin menu."),
    })
}

fn term_properties() -> Value {
    json!({
        "name": text("The term's name."),
        "slug": text("The URL slug. Made from the name when left out."),
        "description": text("A description of the term."),
        "parent_id": number("The parent term, in hierarchical taxonomies."),
        "fields": structure("Custom field values by field name."),
        "language": text("The language code, on sites with several languages."),
    })
}

fn field_group_properties() -> Value {
    json!({
        "title": text("The group's title, shown above its fields."),
        "key": text("A stable key such as `group_hero`. Made up when left out."),
        "description": text("What the group is for."),
        "fields": json!({
            "type": "array",
            "items": { "type": "object" },
            "description": "Field definitions in ACF's JSON shape. Each has `label`, `name` (snake_case), and `type`: one of text, textarea, number, range, email, url, password, wysiwyg, oembed, image, file, gallery, select, checkbox, radio, button_group, true_false, link, post_object, page_link, relationship, user, google_map, date_picker, date_time_picker, time_picker, color_picker, icon_picker, form (embeds one of the site's forms by ID), message, accordion, tab, group, repeater, flexible_content, clone. Optional: `instructions`, `required`, `default_value`, `choices` (list of {value, label}), `multiple`, `min`, `max`, `post_type` (list), `return_format`. `group` and `repeater` take `sub_fields`; `flexible_content` takes `layouts`, each with `name`, `label`, and `sub_fields`.",
        }),
        "location": json!({
            "type": "array",
            "items": { "type": "array", "items": { "type": "object" } },
            "description": "Where the group shows: a list of rule groups, matching when every rule in any one group does. A rule is {param, operator: \"==\" or \"!=\", value}. Params: post_type (a slug or `all`), page_template, page, page_parent, page_type (front_page, top_level, child), options_page (its slug), taxonomy (a slug or `all`), user_form, user_role, nav_menu, nav_menu_item. Example: [[{\"param\": \"post_type\", \"operator\": \"==\", \"value\": \"project\"}]].",
        }),
        "menu_order": number("The order among groups on the same screen."),
        "position": text("One of normal, side, acf_after_title."),
        "active": flag("Whether the group is in use."),
        "show_in_api": flag("Whether its values are served by the content API."),
    })
}

fn menu_properties() -> Value {
    json!({
        "name": text("The menu's name."),
        "slug": text("The menu's slug. Made from the name when left out."),
        "location": text("The menu location it fills, such as `primary` or `footer`."),
        "language": text("The language code, on sites with several languages."),
        "items": json!({
            "type": "array",
            "items": { "type": "object" },
            "description": "The links, in order. Each has `label` and either `entry_id` (an entry, whose title and URL are looked up) or `url`. Optional: `target`, `rel`, `css_class`, `fields`, and `children` (nested items).",
        }),
        "fields": structure("Custom field values for the menu."),
    })
}

fn options_page_properties() -> Value {
    json!({
        "title": text("The page's title."),
        "menu_title": text("A shorter title for the admin menu."),
        "parent_slug": text("The slug of the options page it sits under."),
        "icon": text("An icon name for the admin menu."),
        "capability": text("The capability needed to edit its values. Defaults to `options.manage`."),
        "menu_position": number("The position in the admin menu."),
        "show_in_api": flag("Whether its values are served by the content API."),
    })
}

fn form_properties() -> Value {
    json!({
        "title": text("The form's title."),
        "slug": text("The form's slug, used in its API address. Made from the title when left out."),
        "description": text("A description shown above the form."),
        "active": flag("Whether the form takes submissions."),
        "fields": json!({
            "type": "array",
            "items": { "type": "object" },
            "description": "The form's fields, in order. Each has `type` and `label`, and a `name` (snake_case, made from the label when left out) that values are submitted under. Types: text, textarea, email, phone, number, url, select, radio, checkbox, consent (one box to tick), date, time, name (first and last), address, file, hidden, html (shows `content`), section (a heading), page (starts the next page; `next_label`, `previous_label`). Optional: `description`, `placeholder`, `required`, `error_message`, `default_value`, `choices` (list of {value, label} or strings), `multiple`, `min`, `max`, `max_length`, `pattern` (a regular expression) with `pattern_message`, `allowed_extensions`, `max_file_size` (MB), `max_files`, `width` (full, half, third), `css_class`, and `conditions`: {action: show or hide, match: all or any, rules: [{field: another field's name, operator: is, is_not, contains, not_contains, starts_with, ends_with, greater_than, less_than, is_empty, is_not_empty, value}]}. Keep each field's `id` when changing a form.",
        }),
        "settings": structure("Everything but the fields: `submit_label`; `confirmations` (list of {name, type: message or redirect, message, url, conditions}; the first whose conditions match is used); `notifications` (list of {name, active, to, cc, bcc, reply_to, from_name, subject, message, conditions}); `store_entries`; `save_ip`; `honeypot`; `min_seconds`; `limit_entries`; `closed_message`. Messages, subjects and addresses take merge tags: `{field_name}`, `{all_fields}`, `{form_title}`, `{entry_id}`, `{entry_url}`, `{source_url}`, `{date}`. Left out, the settings stay as they are."),
    })
}

fn redirect_properties() -> Value {
    json!({
        "source": text("The path to redirect from, such as `/old-page`."),
        "destination": text("The path or URL to redirect to."),
        "status_code": number("301, 302, 307, 308, 410, or 451. Defaults to 301."),
        "is_regex": flag("Whether `source` is a regular expression."),
        "active": flag("Whether the redirect is in use."),
    })
}

fn role_properties() -> Value {
    json!({
        "name": text("The role's name."),
        "description": text("What the role is for."),
        "capabilities": texts("The capabilities the role grants. `get_site_overview` lists every capability. `*` grants them all."),
    })
}

fn site_properties() -> Value {
    json!({
        "name": text("The site's name."),
        "domains": texts("The domains the site answers on."),
        "frontend_url": text("Where the site's frontend lives."),
    })
}

macro_rules! tool {
    ($name:literal, $effect:ident, $method:literal $path:literal, $needs:literal, $description:expr, $input:expr $(,)?) => {
        Tool {
            name: $name,
            description: $description,
            effect: Effect::$effect,
            method: $method,
            path: $path,
            needs: $needs,
            input: || $input,
        }
    };
}

pub static TOOLS: &[Tool] = &[
    tool!(
        "get_site_overview", Reads, "GET" "/me", "admin.access",
        "The site at a glance: its post types, taxonomies, options pages, general settings, languages, and what the current user may do. Start here when you need a slug.",
        nothing(),
    ),
    tool!(
        "get_dashboard", Reads, "GET" "/dashboard", "admin.access",
        "Counts of entries by post type, of users and media, and the most recently edited entries.",
        nothing(),
    ),
    // Entries
    tool!(
        "list_entries", Reads, "GET" "/entries", "entries.view",
        "Lists entries (pages, posts, and entries of custom post types), newest first.",
        with_paging(json!({
            "post_type": text("Only entries of this post type slug, such as `page`."),
            "status": text(STATUSES),
            "author": number("Only entries by this user ID."),
            "parent": number("Only children of this entry ID."),
            "language": text("Only entries in this language code."),
        })),
    ),
    tool!(
        "get_entry", Reads, "GET" "/entries/{id}", "entries.view",
        "One entry with its content, custom field values, SEO, terms, and the field groups that apply to it.",
        id_only(),
    ),
    tool!(
        "get_entry_blueprint", Reads, "GET" "/entries/blueprint", "entries.view",
        "The custom fields a new entry of a post type takes: the field groups that apply, with each field's name and type. Call this before filling in `fields`.",
        object(
            json!({
                "post_type": text("The post type's slug."),
                "template": text("The page template, when field groups depend on it."),
                "parent": number("The parent entry's ID, when field groups depend on it."),
            }),
            &["post_type"],
        ),
    ),
    tool!(
        "create_entry", Writes, "POST" "/entries", "entries.create",
        "Creates an entry. It starts as a draft unless `status` says otherwise. Entries have no body field: all of their writing goes in custom `fields`.",
        object(
            merged(
                entry_properties(),
                json!({
                    "post_type": text("The post type's slug, such as `page` or `post`."),
                    "translation_of": number("The entry this one translates. Needs a `language` no other translation uses."),
                }),
            ),
            &["post_type", "title"],
        ),
    ),
    tool!(
        "update_entry", Writes, "PATCH" "/entries/{id}", "entries.edit",
        "Changes an entry. Send only what changes. `fields` replaces all custom field values, so include the ones to keep. Set `status` to `published` to publish, or `trash` to bin it.",
        object(
            merged(
                merged(json!({ "id": number("The entry's ID.") }), entry_properties()),
                json!({ "author_id": number("The user who owns the entry.") }),
            ),
            &["id"],
        ),
    ),
    tool!(
        "delete_entry", Deletes, "DELETE" "/entries/{id}", "entries.delete",
        "Moves an entry to the trash, or with `force` deletes it for good.",
        object(
            json!({
                "id": number("The entry's ID."),
                "force": flag("Delete for good instead of moving to the trash."),
            }),
            &["id"],
        ),
    ),
    tool!(
        "list_entry_revisions", Reads, "GET" "/entries/{id}/revisions", "entries.view",
        "The saved earlier versions of an entry.",
        id_only(),
    ),
    tool!(
        "get_revision", Reads, "GET" "/revisions/{id}", "entries.view",
        "One earlier version of an entry, in full.",
        id_only(),
    ),
    tool!(
        "restore_revision", Writes, "POST" "/revisions/{id}/restoration", "entries.edit",
        "Puts an entry back to how it was in a revision.",
        object(json!({ "id": number("The revision's ID.") }), &["id"]),
    ),
    tool!(
        "analyze_seo", Reads, "POST" "/seo/analyze", "entries.view",
        "Scores a title, slug, custom field values, and SEO values the way the editor's SEO panel does, without saving anything. The writing in the fields is what gets scored.",
        object(
            json!({
                "title": text("The entry's title."),
                "slug": text("The entry's slug."),
                "fields": structure(ENTRY_FIELDS),
                "seo": structure(ENTRY_SEO),
            }),
            &[],
        ),
    ),
    // Terms
    tool!(
        "list_terms", Reads, "GET" "/terms", "entries.view",
        "Lists the terms of a taxonomy, such as its categories or tags.",
        with_paging(json!({
            "taxonomy": text("The taxonomy's slug. Required."),
            "language": text("Only terms in this language code."),
        })),
    ),
    tool!(
        "get_term", Reads, "GET" "/terms/{id}", "entries.view",
        "One term with its custom field values and the field groups that apply to it.",
        id_only(),
    ),
    tool!(
        "create_term", Writes, "POST" "/terms", "terms.manage",
        "Creates a term in a taxonomy.",
        object(
            merged(
                term_properties(),
                json!({
                    "taxonomy": text("The taxonomy's slug."),
                    "translation_of": number("The term this one translates."),
                }),
            ),
            &["taxonomy", "name"],
        ),
    ),
    tool!(
        "update_term", Writes, "PUT" "/terms/{id}", "terms.manage",
        concat!("Changes a term.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "id": number("The term's ID.") }), term_properties()),
            &["id", "name"],
        ),
    ),
    tool!(
        "delete_term", Deletes, "DELETE" "/terms/{id}", "terms.manage",
        "Deletes a term. Entries filed under it lose it.",
        id_only(),
    ),
    // Files handed over to work with
    tool!(
        "list_files", Reads, "GET" "/agent/files", "agent.use",
        "Lists the files the current user has handed over to work with: uploads, chat attachments, and the files unpacked from zip archives. They wait here for a week and are not in the media library until add_files_to_media puts them there.",
        with_paging(json!({ "archive": text("Only files unpacked from the zip archive of this name.") })),
    ),
    tool!(
        "read_file", Reads, "GET" "/agent/files/{id}", "agent.use",
        "One handed-over file's details and, for a text file such as CSV, JSON, or Markdown, its lines. Read a long file in parts with from_line. Images and other binary files have no text to read.",
        object(
            json!({
                "id": number("The file's ID."),
                "from_line": number("The first line to return, counted from 1."),
                "lines": number("How many lines to return: 200 unless you say, 2000 at most."),
            }),
            &["id"],
        ),
    ),
    tool!(
        "upload_file", Writes, "POST" "/agent/files", "agent.use",
        "Hands over a small file by writing its content here, so it can be read or added to the media library. A zip archive is unpacked into its files. For anything large, or any zip or image of real size, do not paste it here: send it as a multipart POST, field `file`, to `/api/mcp/files` on this server with the same Authorization header, for example `curl -H \"Authorization: Bearer $KEY\" -F file=@photos.zip https://the-site/api/mcp/files`. That accepts up to 512 MB and answers with the same list of files.",
        object(
            json!({
                "name": text("The file's name with its extension, such as `people.csv`."),
                "content": text("The file's content."),
                "encoding": text("How the content is written: `text` (the default) or `base64`."),
            }),
            &["name", "content"],
        ),
    ),
    tool!(
        "add_files_to_media", Writes, "POST" "/agent/files/media", "media.upload",
        "Adds handed-over files to the media library, and answers with each new media item's ID and URL, and with the files that were refused and why. Images (JPEG, PNG, GIF, WebP, AVIF), PDF, MP4, WebM, and MP3 can be added. Name the files, or name an archive to add everything unpacked from it. Files leave the handed-over list once added. Use update_media afterwards to give an item its alt text.",
        object(
            json!({
                "files": { "type": "array", "items": { "type": "integer" }, "description": "The IDs of the files to add." },
                "archive": text("Add every file unpacked from the zip archive of this name instead."),
                "keep": { "type": "boolean", "description": "Keep the files in the handed-over list afterwards." },
            }),
            &[],
        ),
    ),
    tool!(
        "delete_file", Writes, "DELETE" "/agent/files/{id}", "agent.use",
        "Throws away a handed-over file. This does not touch the media library.",
        id_only(),
    ),
    // Media
    tool!(
        "list_media", Reads, "GET" "/media", "media.view",
        "Lists the media library, newest first.",
        with_paging(json!({ "kind": text("A MIME type prefix, such as `image/`.") })),
    ),
    tool!(
        "get_media", Reads, "GET" "/media/{id}", "media.view",
        "One media item with its URL, sizes, and details.",
        id_only(),
    ),
    tool!(
        "update_media", Writes, "PUT" "/media/{id}", "media.upload",
        "Changes a media item's alt text, title, or caption. Send all three, since blanks clear them.",
        object(
            json!({
                "id": number("The media item's ID."),
                "alt": text("The alt text."),
                "title": text("The title."),
                "caption": text("The caption."),
            }),
            &["id"],
        ),
    ),
    tool!(
        "delete_media", Deletes, "DELETE" "/media/{id}", "media.delete",
        "Deletes a media item and its files for good.",
        id_only(),
    ),
    // Menus
    tool!(
        "list_menus", Reads, "GET" "/menus", "menus.manage",
        "Lists the navigation menus.",
        nothing(),
    ),
    tool!(
        "get_menu", Reads, "GET" "/menus/{slug}", "menus.manage",
        "One menu with its items.",
        slug_only(),
    ),
    tool!(
        "create_menu", Writes, "POST" "/menus", "menus.manage",
        "Creates a navigation menu.",
        object(menu_properties(), &["name"]),
    ),
    tool!(
        "update_menu", Writes, "PUT" "/menus/{menu}", "menus.manage",
        concat!("Changes a menu and its items.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "menu": text("The slug of the menu to change.") }), menu_properties()),
            &["menu", "name"],
        ),
    ),
    tool!(
        "delete_menu", Deletes, "DELETE" "/menus/{slug}", "menus.manage",
        "Deletes a menu.",
        slug_only(),
    ),
    // Forms
    tool!(
        "list_forms", Reads, "GET" "/forms", "entries.view",
        "Lists the site's forms, with how many entries each has and how many are unread.",
        with_paging(json!({})),
    ),
    tool!(
        "get_form", Reads, "GET" "/forms/{id}", "entries.view",
        "One form with its fields and settings.",
        id_only(),
    ),
    tool!(
        "create_form", Writes, "POST" "/forms", "forms.manage",
        "Creates a form that frontends can render and visitors submit. It starts with a confirmation message and a notification email to the current user.",
        object(form_properties(), &["title"]),
    ),
    tool!(
        "update_form", Writes, "PUT" "/forms/{form}", "forms.manage",
        "Changes a form. `fields` and `settings` replace what the form had, so read it first and send back every field you want kept. Left out, they stay as they are.",
        object(
            merged(json!({ "form": number("The ID of the form to change.") }), form_properties()),
            &["form", "title"],
        ),
    ),
    tool!(
        "duplicate_form", Writes, "POST" "/forms/{form}/copies", "forms.manage",
        "Copies a form with its fields and settings but no entries. The copy starts switched off.",
        object(json!({ "form": number("The ID of the form to copy.") }), &["form"]),
    ),
    tool!(
        "delete_form", Deletes, "DELETE" "/forms/{id}", "forms.manage",
        "Deletes a form with all its entries and uploaded files.",
        id_only(),
    ),
    tool!(
        "list_form_entries", Reads, "GET" "/forms/{form}/entries", "forms.entries",
        "Lists a form's entries, newest first, with each answer as a person reads it.",
        object(
            merged(
                Value::Object(paging()),
                json!({
                    "form": number("The form's ID."),
                    "status": text("One of active, spam, trash. Defaults to active."),
                    "unread": flag("Only entries nobody has opened."),
                    "starred": flag("Only starred entries."),
                }),
            ),
            &["form"],
        ),
    ),
    tool!(
        "get_form_entry", Reads, "GET" "/form-entries/{id}", "forms.entries",
        "One form entry with its answers. Opening it marks it read.",
        id_only(),
    ),
    tool!(
        "update_form_entry", Writes, "PUT" "/form-entries/{entry}", "forms.entries",
        "Marks a form entry read or unread, stars it, or moves it to spam or the trash.",
        object(
            json!({
                "entry": number("The entry's ID."),
                "read": flag("Whether it has been read."),
                "starred": flag("Whether it is starred."),
                "status": text("One of active, spam, trash."),
            }),
            &["entry"],
        ),
    ),
    tool!(
        "delete_form_entry", Deletes, "DELETE" "/form-entries/{id}", "forms.entries",
        "Deletes a form entry and the files uploaded with it.",
        id_only(),
    ),
    // Post types
    tool!(
        "list_post_types", Reads, "GET" "/post-types", "admin.access",
        "Lists the post types, built in and custom.",
        nothing(),
    ),
    tool!(
        "create_post_type", Writes, "POST" "/post-types", "post_types.manage",
        "Creates a custom post type, which gets its own admin menu item, editor, and API endpoint.",
        object(
            merged(
                json!({ "slug": text("A lowercase slug of up to 40 characters, such as `project`. It cannot change later.") }),
                post_type_properties(),
            ),
            &["slug", "name", "singular_name"],
        ),
    ),
    tool!(
        "update_post_type", Writes, "PUT" "/post-types/{slug}", "post_types.manage",
        concat!("Changes a post type.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "slug": text("The slug of the post type to change.") }), post_type_properties()),
            &["slug", "name", "singular_name"],
        ),
    ),
    tool!(
        "delete_post_type", Deletes, "DELETE" "/post-types/{slug}", "post_types.manage",
        "Deletes a custom post type.",
        slug_only(),
    ),
    // Taxonomies
    tool!(
        "list_taxonomies", Reads, "GET" "/taxonomies", "admin.access",
        "Lists the taxonomies, such as categories and tags.",
        nothing(),
    ),
    tool!(
        "create_taxonomy", Writes, "POST" "/taxonomies", "post_types.manage",
        "Creates a taxonomy for filing entries under terms.",
        object(
            merged(
                json!({ "slug": text("A lowercase slug of up to 40 characters, such as `topic`. It cannot change later.") }),
                taxonomy_properties(),
            ),
            &["slug", "name", "singular_name"],
        ),
    ),
    tool!(
        "update_taxonomy", Writes, "PUT" "/taxonomies/{slug}", "post_types.manage",
        concat!("Changes a taxonomy.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "slug": text("The slug of the taxonomy to change.") }), taxonomy_properties()),
            &["slug", "name", "singular_name"],
        ),
    ),
    tool!(
        "delete_taxonomy", Deletes, "DELETE" "/taxonomies/{slug}", "post_types.manage",
        "Deletes a taxonomy and its terms.",
        slug_only(),
    ),
    // Field groups
    tool!(
        "list_field_groups", Reads, "GET" "/field-groups", "fields.manage",
        "Lists the custom field groups.",
        nothing(),
    ),
    tool!(
        "get_field_group", Reads, "GET" "/field-groups/{id}", "fields.manage",
        "One field group with its field definitions and location rules.",
        id_only(),
    ),
    tool!(
        "create_field_group", Writes, "POST" "/field-groups", "fields.manage",
        "Creates a group of custom fields and says where it shows.",
        object(field_group_properties(), &["title"]),
    ),
    tool!(
        "update_field_group", Writes, "PUT" "/field-groups/{id}", "fields.manage",
        concat!("Changes a field group.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "id": number("The field group's ID.") }), field_group_properties()),
            &["id", "title"],
        ),
    ),
    tool!(
        "delete_field_group", Deletes, "DELETE" "/field-groups/{id}", "fields.manage",
        "Deletes a field group. Values already stored stay on their entries.",
        id_only(),
    ),
    tool!(
        "export_field_groups", Reads, "GET" "/field-groups/export", "fields.manage",
        "Every field group as ACF-compatible JSON.",
        nothing(),
    ),
    tool!(
        "import_field_groups", Writes, "POST" "/field-groups/import", "fields.manage",
        "Imports field groups from ACF's JSON export. A group whose key already exists is updated.",
        object(
            json!({ "groups": { "description": "One field group, or a list of them, as ACF's \"Export as JSON\" writes them." } }),
            &["groups"],
        ),
    ),
    // Options pages
    tool!(
        "list_options_pages", Reads, "GET" "/options-pages", "admin.access",
        "Lists the options pages, which hold site-wide custom field values.",
        nothing(),
    ),
    tool!(
        "create_options_page", Writes, "POST" "/options-pages", "fields.manage",
        "Creates an options page. Give it fields with a field group whose location is `options_page == its slug`.",
        object(
            merged(
                json!({ "slug": text("A lowercase slug, such as `site-settings`. It cannot change later.") }),
                options_page_properties(),
            ),
            &["slug", "title"],
        ),
    ),
    tool!(
        "update_options_page", Writes, "PUT" "/options-pages/{slug}", "fields.manage",
        concat!("Changes an options page.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "slug": text("The slug of the options page to change.") }), options_page_properties()),
            &["slug", "title"],
        ),
    ),
    tool!(
        "delete_options_page", Deletes, "DELETE" "/options-pages/{slug}", "fields.manage",
        "Deletes an options page and its values.",
        slug_only(),
    ),
    tool!(
        "get_option_values", Reads, "GET" "/options-pages/{slug}/values", "admin.access",
        "An options page's stored values and the fields it takes.",
        slug_only(),
    ),
    tool!(
        "update_option_values", Writes, "PUT" "/options-pages/{slug}/values", "admin.access",
        "Saves an options page's values. `fields` replaces them all, so include the ones to keep.",
        object(
            json!({
                "slug": text("The options page's slug."),
                "fields": structure("The values by field name."),
            }),
            &["slug", "fields"],
        ),
    ),
    // SEO
    tool!(
        "get_seo_settings", Reads, "GET" "/seo/settings", "seo.manage",
        "The site-wide SEO settings: title templates, social defaults, robots.txt, sitemap, and per-post-type overrides.",
        nothing(),
    ),
    tool!(
        "update_seo_settings", Writes, "PUT" "/seo/settings", "seo.manage",
        "Saves the site-wide SEO settings. Read them first and send the whole `settings` object back with your changes.",
        object(
            json!({ "settings": structure("The SEO settings, in the shape `get_seo_settings` returns.") }),
            &["settings"],
        ),
    ),
    tool!(
        "list_redirects", Reads, "GET" "/seo/redirects", "seo.manage",
        "Lists the URL redirects.",
        with_paging(json!({})),
    ),
    tool!(
        "create_redirect", Writes, "POST" "/seo/redirects", "seo.manage",
        "Creates a URL redirect.",
        object(redirect_properties(), &["source", "destination"]),
    ),
    tool!(
        "update_redirect", Writes, "PUT" "/seo/redirects/{id}", "seo.manage",
        concat!("Changes a redirect.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "id": number("The redirect's ID.") }), redirect_properties()),
            &["id", "source", "destination"],
        ),
    ),
    tool!(
        "delete_redirect", Deletes, "DELETE" "/seo/redirects/{id}", "seo.manage",
        "Deletes a redirect.",
        id_only(),
    ),
    // Users and roles
    tool!(
        "list_users", Reads, "GET" "/users", "users.view",
        "Lists the site's users.",
        with_paging(json!({ "role": text("Only users with this role slug.") })),
    ),
    tool!(
        "get_user", Reads, "GET" "/users/{id}", "users.view",
        "One user with their role and custom field values.",
        id_only(),
    ),
    tool!(
        "create_user", Writes, "POST" "/users", "users.manage",
        "Creates a user.",
        object(
            json!({
                "name": text("The user's name."),
                "email": text("The user's email address."),
                "password": text("A strong password."),
                "role": text("The role's slug, such as `editor`."),
            }),
            &["name", "email", "password", "role"],
        ),
    ),
    tool!(
        "update_user", Writes, "PUT" "/users/{id}", "users.manage",
        concat!("Changes a user. Leave `password` out to keep it.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            json!({
                "id": number("The user's ID."),
                "name": text("The user's name."),
                "email": text("The user's email address."),
                "password": text("A new password. Leave out to keep the current one."),
                "role": text("The role's slug."),
                "status": text("`active` or `suspended`."),
                "fields": structure("Custom field values by field name."),
            }),
            &["id", "name", "email", "role", "status"],
        ),
    ),
    tool!(
        "delete_user", Deletes, "DELETE" "/users/{id}", "users.manage",
        "Deletes a user.",
        id_only(),
    ),
    tool!(
        "list_roles", Reads, "GET" "/roles", "users.view",
        "Lists the roles and the capabilities each grants.",
        nothing(),
    ),
    tool!(
        "create_role", Writes, "POST" "/roles", "roles.manage",
        "Creates a role.",
        object(
            merged(json!({ "slug": text("A lowercase slug. It cannot change later.") }), role_properties()),
            &["slug", "name"],
        ),
    ),
    tool!(
        "update_role", Writes, "PUT" "/roles/{slug}", "roles.manage",
        concat!("Changes a role.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(json!({ "slug": text("The slug of the role to change.") }), role_properties()),
            &["slug", "name"],
        ),
    ),
    tool!(
        "delete_role", Deletes, "DELETE" "/roles/{slug}", "roles.manage",
        "Deletes a role.",
        slug_only(),
    ),
    // Settings
    tool!(
        "get_settings", Reads, "GET" "/settings", "settings.manage",
        "The general settings: site name, tagline, languages, front page, registration, and menu locations.",
        nothing(),
    ),
    tool!(
        "update_settings", Writes, "PUT" "/settings", "settings.manage",
        "Saves the general settings. Read them first and send the whole `settings` object back with your changes.",
        object(
            json!({ "settings": structure("The general settings, in the shape `get_settings` returns.") }),
            &["settings"],
        ),
    ),
    tool!(
        "get_cache_status", Reads, "GET" "/cache", "settings.manage",
        "How much the content API's response cache holds.",
        nothing(),
    ),
    tool!(
        "flush_cache", Writes, "DELETE" "/cache", "settings.manage",
        "Empties the content API's response cache.",
        nothing(),
    ),
    // Sites
    tool!(
        "list_sites", Reads, "GET" "/sites", "sites.manage",
        "Lists the other websites this install serves.",
        nothing(),
    ),
    tool!(
        "create_site", Writes, "POST" "/sites", "sites.manage",
        "Adds a website to this install, with its own content and its own first administrator.",
        object(
            merged(
                site_properties(),
                json!({
                    "slug": text("A short lowercase slug. Made from the name when left out."),
                    "admin_name": text("The first administrator's name."),
                    "admin_email": text("The first administrator's email address."),
                    "admin_password": text("The first administrator's password, of at least 12 characters."),
                }),
            ),
            &["name", "admin_name", "admin_email", "admin_password"],
        ),
    ),
    tool!(
        "update_site", Writes, "PUT" "/sites/{slug}", "sites.manage",
        concat!("Changes a website's name, domains, or frontend address, or switches it off.", " This replaces the whole record, so read it first and send back every value you want kept."),
        object(
            merged(
                merged(json!({ "slug": text("The slug of the site to change.") }), site_properties()),
                json!({ "active": flag("Whether the site is served.") }),
            ),
            &["slug", "name"],
        ),
    ),
    tool!(
        "delete_site", Deletes, "DELETE" "/sites/{slug}", "sites.manage",
        "Deletes a website with all of its content, users, and uploads. This cannot be undone.",
        object(
            json!({
                "slug": text("The slug of the site to delete."),
                "confirm": text("The same slug again, to show the deletion is meant."),
            }),
            &["slug", "confirm"],
        ),
    ),
];
