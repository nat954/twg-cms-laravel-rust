//! SEO fields written by the site's configured AI model from an entry's content.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::cms::agent;
use crate::cms::seo::{SeoSettings, strip_html, truncate};
use crate::cms::settings::General;
use crate::models::Setting;

const TITLE_LIMIT: usize = 60;
const DESCRIPTION_LIMIT: usize = 160;

const INSTRUCTIONS: &str = "You write search engine metadata for web pages. \
You are given one page of a website. Write metadata that describes that page accurately, \
in the language the page is written in, in plain natural wording with no clickbait and no quotation marks. \
Use only facts found in the page. Answer with one JSON object and nothing else, with these string keys: \
\"title\" (the page's search result title, without the site name), \
\"description\" (a meta description of 120 to 155 characters that says what the page offers and invites a click), \
\"focus_keyword\" (the two to four word phrase people would search to find this page, in lower case), \
\"og_title\" (a headline for social media shares, up to 70 characters, without the site name), \
\"og_description\" (one or two friendly sentences for social media shares, up to 200 characters). \
Put the focus keyword near the start of the title and use it once in the description.";

#[laravel::input]
#[validate(authenticated)]
pub struct Subject {
    post_type: Option<String>,
    title: Option<String>,
    slug: Option<String>,
    content: Option<String>,
    excerpt: Option<String>,
    #[serde(default)]
    fields: Value,
    /// A keyword the editor has already chosen, which the model then writes around.
    focus_keyword: Option<String>,
}

pub async fn store(Valid(subject): Valid<Subject>) -> laravel::Result<Json<Value>> {
    let general = General::read().await?;
    let settings: SeoSettings = Setting::read(SeoSettings::KEY).await?;

    // The site name is added after the title, so the model writes within what is left.
    let suffix = format!(" {} {}", settings.separator, general.site_name);
    let room = TITLE_LIMIT.saturating_sub(suffix.chars().count()).max(30);

    let written = match agent::complete_json(INSTRUCTIONS, &prompt(&subject, &general, room)).await? {
        Ok(written) => written,
        Err(problem) => invalid!(ai => problem),
    };

    let text = |key: &str, limit: usize| {
        written[key]
            .as_str()
            .map(|text| truncate(text.trim().trim_matches('"'), limit))
            .filter(|text| !text.is_empty())
    };
    let Some(title) = text("title", TITLE_LIMIT) else {
        invalid!(ai => "The model did not answer in the expected format. Try again.");
    };
    let title = if title.chars().count() + suffix.chars().count() <= TITLE_LIMIT {
        format!("{title} %sep% %sitename%")
    } else {
        title
    };

    Ok(Json(json!({ "data": {
        "title": title,
        "description": text("description", DESCRIPTION_LIMIT),
        "focus_keyword": text("focus_keyword", 80).map(|keyword| keyword.to_lowercase()),
        "og_title": text("og_title", 90),
        "og_description": text("og_description", 200),
    } })))
}

fn prompt(subject: &Subject, general: &General, title_room: usize) -> String {
    let mut lines = vec![
        format!("Website: {}", general.site_name),
        format!("Website tagline: {}", general.tagline),
        format!("Kind of page: {}", subject.post_type.as_deref().unwrap_or("page")),
        format!("Page title: {}", subject.title.as_deref().unwrap_or_default()),
        format!("URL slug: {}", subject.slug.as_deref().unwrap_or_default()),
        format!("Keep \"title\" within {title_room} characters."),
    ];

    if let Some(keyword) = subject
        .focus_keyword
        .as_deref()
        .filter(|keyword| !keyword.trim().is_empty())
    {
        lines.push(format!("The focus keyword is already chosen. Use exactly: {keyword}"));
    }
    if let Some(excerpt) = subject.excerpt.as_deref().filter(|excerpt| !excerpt.trim().is_empty()) {
        lines.push(format!("Excerpt: {excerpt}"));
    }

    let content = strip_html(subject.content.as_deref().unwrap_or_default());
    if !content.is_empty() {
        lines.push(format!("\nPage content:\n{}", truncate(&content, 6000)));
    }

    let mut fields = Vec::new();
    field_text("", &subject.fields, &mut fields);
    if !fields.is_empty() {
        lines.push(format!("\nCustom fields:\n{}", truncate(&fields.join("\n"), 6000)));
    }

    lines.join("\n")
}

/// Collects the writing inside custom field values, however deeply repeaters
/// and layouts nest it. Numbers are skipped: they are mostly media and entry IDs.
fn field_text(name: &str, value: &Value, lines: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let text = strip_html(text);

            if text.split_whitespace().count() > 1 {
                lines.push(format!("{name}: {text}"));
            }
        }
        Value::Array(items) => items.iter().for_each(|item| field_text(name, item, lines)),
        Value::Object(map) => map
            .iter()
            .filter(|(key, _)| key.as_str() != "acf_fc_layout")
            .for_each(|(key, value)| field_text(key, value, lines)),
        _ => {}
    }
}
