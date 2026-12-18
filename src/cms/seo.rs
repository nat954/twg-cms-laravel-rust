//! Search engine metadata: site-wide settings, each entry's overrides, the
//! `<head>` a frontend should render, sitemaps, and content analysis.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cms::content::{Presenter, media_json};
use crate::cms::fields;
use crate::cms::settings::{General, frontend_url};
use crate::models::{Entry, Media, PostType, Taxonomy, Term};

/// Site-wide SEO settings, stored under the `seo` key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeoSettings {
    pub separator: String,
    pub title_template: String,
    pub description_template: String,
    pub homepage_title: String,
    pub homepage_description: String,
    /// For the pages of taxonomy terms, such as a category's archive.
    pub term_title_template: String,
    pub term_description_template: String,
    pub default_og_image: Option<u64>,
    pub twitter_card: String,
    pub twitter_site: String,
    /// Whether the site lives on `www.`. Canonical URLs, social cards, schema
    /// and sitemaps all use the one form, whichever way the frontend URL is written.
    pub canonical_www: bool,
    /// Asks search engines to stay away from the whole site.
    pub noindex_site: bool,
    pub robots_txt: String,
    pub sitemap_enabled: bool,
    pub breadcrumbs_home_label: String,
    pub knowledge_graph: KnowledgeGraph,
    /// Meta tags that prove site ownership, such as `google-site-verification`.
    pub verification: HashMap<String, String>,
    /// Overrides for each post type, keyed by its slug.
    pub post_types: HashMap<String, PostTypeSeo>,
    /// Overrides for each taxonomy's term pages, keyed by its slug.
    pub taxonomies: HashMap<String, PostTypeSeo>,
}

impl Default for SeoSettings {
    fn default() -> Self {
        Self {
            separator: "-".to_owned(),
            title_template: "%title% %sep% %sitename%".to_owned(),
            description_template: "%excerpt%".to_owned(),
            homepage_title: "%sitename% %sep% %tagline%".to_owned(),
            homepage_description: "%tagline%".to_owned(),
            term_title_template: "%term% %sep% %sitename%".to_owned(),
            term_description_template: "%term_description%".to_owned(),
            default_og_image: None,
            twitter_card: "summary_large_image".to_owned(),
            twitter_site: String::new(),
            canonical_www: false,
            noindex_site: false,
            robots_txt: String::new(),
            sitemap_enabled: true,
            breadcrumbs_home_label: "Home".to_owned(),
            knowledge_graph: KnowledgeGraph::default(),
            verification: HashMap::new(),
            post_types: HashMap::new(),
            taxonomies: HashMap::new(),
        }
    }
}

impl SeoSettings {
    pub const KEY: &'static str = "seo";

    /// The frontend's address on the host form the site has chosen.
    pub fn site_url(&self) -> String {
        on_host_form(&frontend_url(), self.canonical_www)
    }

    /// Whether a taxonomy's term pages belong in the sitemap.
    pub fn lists_taxonomy(&self, slug: &str) -> bool {
        !self.noindex_site
            && !self
                .taxonomies
                .get(slug)
                .is_some_and(|seo| seo.noindex || seo.exclude_from_sitemap)
    }

    pub fn url(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            return path.to_owned();
        }

        format!("{}{}", self.site_url(), if path == "/" { "" } else { path })
    }
}

/// Adds or removes a leading `www.`. Addresses that cannot take one, such as
/// `localhost` or an IP address, are left alone.
pub fn on_host_form(url: &str, www: bool) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let (host, tail) = rest.split_at(rest.find(['/', ':']).unwrap_or(rest.len()));
    let bare = host.strip_prefix("www.").unwrap_or(host);
    let takes_www = bare.contains('.') && bare.parse::<std::net::IpAddr>().is_err();

    match (www, takes_www) {
        (true, true) => format!("{scheme}://www.{bare}{tail}"),
        (true, false) => url.to_owned(),
        (false, _) => format!("{scheme}://{bare}{tail}"),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KnowledgeGraph {
    /// `Organization` or `Person`.
    pub kind: String,
    pub name: String,
    pub logo: Option<u64>,
    pub same_as: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PostTypeSeo {
    pub title_template: Option<String>,
    pub description_template: Option<String>,
    pub schema_type: Option<String>,
    pub noindex: bool,
    pub exclude_from_sitemap: bool,
}

/// One entry's SEO overrides, stored in its `seo` column.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EntrySeo {
    pub title: Option<String>,
    pub description: Option<String>,
    pub focus_keyword: Option<String>,
    pub canonical: Option<String>,
    /// Any of `noindex`, `nofollow`, `noarchive`, `nosnippet`, `noimageindex`.
    pub robots: Vec<String>,
    pub og_title: Option<String>,
    pub og_description: Option<String>,
    pub og_image: Option<u64>,
    pub twitter_title: Option<String>,
    pub twitter_description: Option<String>,
    pub twitter_image: Option<u64>,
    pub schema_type: Option<String>,
    /// Extra JSON-LD nodes to add to the page's graph.
    pub schema: Option<Value>,
    pub breadcrumb_title: Option<String>,
}

const ROBOTS_DIRECTIVES: &[&str] = &["noindex", "nofollow", "noarchive", "nosnippet", "noimageindex"];

impl EntrySeo {
    pub fn of(entry: &Entry) -> Self {
        serde_json::from_value(entry.seo.clone()).unwrap_or_default()
    }

    /// Drops blank values and unknown robots directives before storing.
    pub fn cleaned(mut self) -> Self {
        fn clean(value: &mut Option<String>) {
            *value = value
                .take()
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty());
        }

        clean(&mut self.title);
        clean(&mut self.description);
        clean(&mut self.focus_keyword);
        clean(&mut self.canonical);
        clean(&mut self.og_title);
        clean(&mut self.og_description);
        clean(&mut self.twitter_title);
        clean(&mut self.twitter_description);
        clean(&mut self.schema_type);
        clean(&mut self.breadcrumb_title);

        self.robots
            .retain(|directive| ROBOTS_DIRECTIVES.contains(&directive.as_str()));
        self.robots.dedup();
        self.schema = self
            .schema
            .take()
            .filter(|schema| schema.is_object() || schema.is_array());

        self
    }
}

/// What metadata is worked out from: a stored entry, or one still being edited.
pub struct Page<'a> {
    pub title: &'a str,
    pub excerpt: Option<&'a str>,
    /// The writing in the page's custom fields, as HTML.
    pub body: String,
    pub post_type: &'a str,
    pub path: String,
    pub is_front_page: bool,
    pub featured_media_id: Option<u64>,
    pub seo: &'a EntrySeo,
}

impl<'a> Page<'a> {
    pub fn of(entry: &'a Entry, seo: &'a EntrySeo, presenter: &Presenter) -> Self {
        Self {
            title: &entry.title,
            excerpt: entry.excerpt.as_deref(),
            body: fields::body(&entry.fields),
            post_type: &entry.post_type,
            path: presenter.public_path(entry),
            is_front_page: presenter.general.front_page_id == Some(entry.id),
            featured_media_id: entry.featured_media_id,
            seo,
        }
    }
}

/// A page's titles, descriptions, addresses and images, after templates and fallbacks.
pub struct Meta {
    pub title: String,
    pub description: String,
    pub url: String,
    pub canonical: String,
    pub og_title: String,
    pub og_description: String,
    pub twitter_title: String,
    pub twitter_description: String,
    pub image_id: Option<u64>,
    pub twitter_image_id: Option<u64>,
}

pub fn meta(page: &Page<'_>, general: &General, settings: &SeoSettings) -> Meta {
    let seo = page.seo;
    let type_seo = settings.post_types.get(page.post_type).cloned().unwrap_or_default();

    let excerpt = page
        .excerpt
        .filter(|excerpt| !excerpt.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| truncate(&strip_html(&page.body), 160));

    let variables = Variables {
        title: page.title,
        excerpt: &excerpt,
        ..Variables::default()
    };
    let render = |template: &str| variables.render(template, general, settings);

    let title = match (&seo.title, page.is_front_page) {
        (Some(title), _) => render(title),
        (None, true) => render(&settings.homepage_title),
        (None, false) => render(type_seo.title_template.as_deref().unwrap_or(&settings.title_template)),
    };

    let description = match (&seo.description, page.is_front_page) {
        (Some(description), _) => render(description),
        (None, true) if !general.tagline.is_empty() => render(&settings.homepage_description),
        _ => render(
            type_seo
                .description_template
                .as_deref()
                .unwrap_or(&settings.description_template),
        ),
    };

    let url = settings.url(&page.path);
    let canonical = seo
        .canonical
        .as_deref()
        .map(|canonical| settings.url(canonical))
        .unwrap_or_else(|| url.clone());

    let og_title = seo.og_title.clone().unwrap_or_else(|| title.clone());
    let og_description = seo.og_description.clone().unwrap_or_else(|| description.clone());
    let image_id = seo.og_image.or(page.featured_media_id).or(settings.default_og_image);

    Meta {
        twitter_title: seo.twitter_title.clone().unwrap_or_else(|| og_title.clone()),
        twitter_description: seo
            .twitter_description
            .clone()
            .unwrap_or_else(|| og_description.clone()),
        twitter_image_id: seo.twitter_image.or(image_id),
        title,
        description,
        url,
        canonical,
        og_title,
        og_description,
        image_id,
    }
}

/// What a template's `%variables%` stand for on one page.
#[derive(Default)]
struct Variables<'a> {
    title: &'a str,
    excerpt: &'a str,
    term: &'a str,
    taxonomy: &'a str,
    term_description: &'a str,
}

impl Variables<'_> {
    fn render(&self, template: &str, general: &General, settings: &SeoSettings) -> String {
        collapse(
            &template
                .replace("%title%", self.title)
                .replace("%sitename%", &general.site_name)
                .replace("%tagline%", &general.tagline)
                .replace("%sitedesc%", &general.tagline)
                .replace("%sep%", &settings.separator)
                .replace("%excerpt%", self.excerpt)
                .replace("%term_description%", self.term_description)
                .replace("%term%", self.term)
                .replace("%taxonomy%", self.taxonomy)
                .replace("%currentyear%", &laravel::now().year().to_string()),
            &settings.separator,
        )
    }
}

/// The metadata a frontend renders in `<head>` for a term's page.
pub fn term_head(taxonomy: &Taxonomy, term: &Term, path: &str, general: &General, settings: &SeoSettings) -> Value {
    let taxonomy_seo = settings.taxonomies.get(&taxonomy.slug).cloned().unwrap_or_default();
    let described = strip_html(term.description.as_deref().unwrap_or_default());
    let variables = Variables {
        title: &term.name,
        excerpt: &described,
        term: &term.name,
        taxonomy: &taxonomy.singular_name,
        term_description: &described,
    };

    let title = variables.render(
        taxonomy_seo
            .title_template
            .as_deref()
            .unwrap_or(&settings.term_title_template),
        general,
        settings,
    );
    let description = variables.render(
        taxonomy_seo
            .description_template
            .as_deref()
            .unwrap_or(&settings.term_description_template),
        general,
        settings,
    );
    let url = settings.url(path);
    let robots = if settings.noindex_site || taxonomy_seo.noindex {
        "noindex, follow"
    } else {
        "index, follow, max-snippet:-1, max-image-preview:large, max-video-preview:-1"
    };

    json!({
        "title": title,
        "description": description,
        "canonical": url,
        "robots": robots,
        "og": {
            "type": "website",
            "title": title,
            "description": description,
            "url": url,
            "site_name": general.site_name,
            "locale": general.language,
        },
        "twitter": {
            "card": settings.twitter_card,
            "site": settings.twitter_site,
            "title": title,
            "description": description,
        },
    })
}

/// The metadata a frontend renders in `<head>` for one entry.
pub async fn head(entry: &Entry, presenter: &Presenter, settings: &SeoSettings) -> laravel::Result<Value> {
    let seo = EntrySeo::of(entry);
    let general = &presenter.general;
    let type_seo = settings.post_types.get(&entry.post_type).cloned().unwrap_or_default();
    let Meta {
        title,
        description,
        url,
        canonical,
        og_title,
        og_description,
        twitter_title,
        twitter_description,
        image_id,
        twitter_image_id,
    } = meta(&Page::of(entry, &seo, presenter), general, settings);

    let noindex =
        settings.noindex_site || type_seo.noindex || seo.robots.iter().any(|directive| directive == "noindex");
    let mut robots = vec![if noindex { "noindex" } else { "index" }.to_owned()];
    robots.push(
        if seo.robots.iter().any(|directive| directive == "nofollow") {
            "nofollow"
        } else {
            "follow"
        }
        .to_owned(),
    );
    robots.extend(
        seo.robots
            .iter()
            .filter(|directive| !matches!(directive.as_str(), "noindex" | "nofollow"))
            .cloned(),
    );
    if !noindex {
        robots.extend(["max-snippet:-1", "max-image-preview:large", "max-video-preview:-1"].map(str::to_owned));
    }

    let logo_id = settings.knowledge_graph.logo;

    let wanted: Vec<u64> = [image_id, twitter_image_id, logo_id].into_iter().flatten().collect();
    let mut images = HashMap::new();
    if !wanted.is_empty() {
        for media in Media::find_many(wanted).await? {
            images.insert(media.id, media_json(&media).await?);
        }
    }
    let image = image_id.and_then(|id| images.get(&id));
    let twitter_image = twitter_image_id.and_then(|id| images.get(&id));

    let breadcrumbs = breadcrumbs(entry, presenter, settings, &seo).await?;
    let schema_type = seo.schema_type.clone().or(type_seo.schema_type).unwrap_or_else(|| {
        if entry.post_type == "page" {
            "WebPage"
        } else {
            "Article"
        }
        .to_owned()
    });

    Ok(json!({
        "title": title,
        "description": description,
        "canonical": canonical,
        "robots": robots.join(", "),
        "focus_keyword": seo.focus_keyword,
        "og": {
            "type": if schema_type == "WebPage" { "website" } else { "article" },
            "title": og_title,
            "description": og_description,
            "url": canonical,
            "site_name": general.site_name,
            "locale": general.language,
            "image": image,
            "published_time": entry.published_at,
            "modified_time": entry.updated_at,
        },
        "twitter": {
            "card": settings.twitter_card,
            "site": settings.twitter_site,
            "title": twitter_title,
            "description": twitter_description,
            "image": twitter_image.and_then(|image| image.get("url")),
        },
        "breadcrumbs": breadcrumbs,
        "schema": schema_graph(SchemaInput {
            entry,
            seo: &seo,
            settings,
            site_name: &general.site_name,
            language: &general.language,
            schema_type: &schema_type,
            title: &title,
            description: &description,
            url: &url,
            image,
            logo: logo_id.and_then(|id| images.get(&id)),
            breadcrumbs: &breadcrumbs,
        }),
        "verification": settings.verification,
    }))
}

async fn breadcrumbs(
    entry: &Entry,
    presenter: &Presenter,
    settings: &SeoSettings,
    seo: &EntrySeo,
) -> laravel::Result<Vec<Value>> {
    let crumb = |title: &str, path: &str| json!({ "title": title, "path": path, "url": settings.url(path) });

    let mut trail = vec![crumb(
        seo.breadcrumb_title.as_deref().unwrap_or(&entry.title),
        &presenter.public_path(entry),
    )];

    let mut parent_id = entry.parent_id;
    let mut depth = 0;

    while let Some(id) = parent_id
        && depth < 20
    {
        let Some(parent) = Entry::find(id).await? else {
            break;
        };

        let title = EntrySeo::of(&parent)
            .breadcrumb_title
            .unwrap_or_else(|| parent.title.clone());
        trail.push(crumb(&title, &presenter.public_path(&parent)));

        parent_id = parent.parent_id;
        depth += 1;
    }

    if let Some(post_type) = presenter.post_types.get(&entry.post_type)
        && post_type.has_archive
        && !post_type.base_path().is_empty()
    {
        trail.push(crumb(&post_type.name, &post_type.base_path()));
    }

    if presenter.general.front_page_id != Some(entry.id) {
        trail.push(crumb(&settings.breadcrumbs_home_label, "/"));
    }

    trail.reverse();

    Ok(trail)
}

struct SchemaInput<'a> {
    entry: &'a Entry,
    seo: &'a EntrySeo,
    settings: &'a SeoSettings,
    site_name: &'a str,
    language: &'a str,
    schema_type: &'a str,
    title: &'a str,
    description: &'a str,
    url: &'a str,
    image: Option<&'a Value>,
    logo: Option<&'a Value>,
    breadcrumbs: &'a [Value],
}

/// A schema.org JSON-LD graph: the site, its publisher, the page, its
/// breadcrumbs, and an article node for article-like entries.
fn schema_graph(input: SchemaInput<'_>) -> Value {
    let site = input.settings.site_url();
    let graph_owner = &input.settings.knowledge_graph;
    let publisher_kind = if graph_owner.kind == "Person" {
        "Person"
    } else {
        "Organization"
    };
    let publisher_id = format!("{site}/#{}", publisher_kind.to_lowercase());
    let publisher_name = if graph_owner.name.is_empty() {
        input.site_name
    } else {
        &graph_owner.name
    };

    let mut graph = vec![
        json!({
            "@type": publisher_kind,
            "@id": publisher_id,
            "name": publisher_name,
            "url": site,
            "logo": input.logo.map(|logo| json!({ "@type": "ImageObject", "url": logo["url"] })),
            "sameAs": graph_owner.same_as,
        }),
        json!({
            "@type": "WebSite",
            "@id": format!("{site}/#website"),
            "url": site,
            "name": input.site_name,
            "publisher": { "@id": publisher_id },
            "inLanguage": input.language,
        }),
        json!({
            "@type": "BreadcrumbList",
            "@id": format!("{}#breadcrumb", input.url),
            "itemListElement": input.breadcrumbs.iter().enumerate().map(|(index, crumb)| json!({
                "@type": "ListItem",
                "position": index + 1,
                "name": crumb["title"],
                "item": crumb["url"],
            })).collect::<Vec<_>>(),
        }),
        json!({
            "@type": "WebPage",
            "@id": format!("{}#webpage", input.url),
            "url": input.url,
            "name": input.title,
            "description": input.description,
            "isPartOf": { "@id": format!("{site}/#website") },
            "breadcrumb": { "@id": format!("{}#breadcrumb", input.url) },
            "primaryImageOfPage": input.image.map(|image| json!({ "@type": "ImageObject", "url": image["url"] })),
            "datePublished": input.entry.published_at,
            "dateModified": input.entry.updated_at,
            "inLanguage": input.language,
        }),
    ];

    if !matches!(input.schema_type, "WebPage" | "None" | "") {
        graph.push(json!({
            "@type": input.schema_type,
            "@id": format!("{}#richSnippet", input.url),
            "headline": input.entry.title,
            "description": input.description,
            "image": input.image.map(|image| image["url"].clone()),
            "datePublished": input.entry.published_at,
            "dateModified": input.entry.updated_at,
            "publisher": { "@id": publisher_id },
            "mainEntityOfPage": { "@id": format!("{}#webpage", input.url) },
            "inLanguage": input.language,
        }));
    }

    match &input.seo.schema {
        Some(Value::Array(nodes)) => graph.extend(nodes.iter().cloned()),
        Some(node) => graph.push(node.clone()),
        None => {}
    }

    json!({ "@context": "https://schema.org", "@graph": graph })
}

/// Whether an entry belongs in the sitemap.
pub fn in_sitemap(entry: &Entry, post_type: &PostType, settings: &SeoSettings) -> bool {
    let type_seo = settings.post_types.get(&post_type.slug);

    entry.is_live()
        && post_type.is_public
        && !settings.noindex_site
        && !type_seo.is_some_and(|seo| seo.noindex || seo.exclude_from_sitemap)
        && !EntrySeo::of(entry)
            .robots
            .iter()
            .any(|directive| directive == "noindex")
}

pub fn robots_txt(settings: &SeoSettings, sitemap_url: &str) -> String {
    let mut lines = if settings.noindex_site {
        "User-agent: *\nDisallow: /\n".to_owned()
    } else if settings.robots_txt.trim().is_empty() {
        "User-agent: *\nDisallow:\n".to_owned()
    } else {
        format!("{}\n", settings.robots_txt.trim())
    };

    if settings.sitemap_enabled && !settings.noindex_site {
        lines.push_str(&format!("\nSitemap: {sitemap_url}\n"));
    }

    lines
}

pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Scores how well an entry is optimized for its focus keyword.
/// `body` is the HTML written in the entry's custom fields.
pub fn analyze(title: &str, slug: &str, body: &str, seo: &EntrySeo) -> Value {
    let keyword = seo.focus_keyword.clone().unwrap_or_default().trim().to_lowercase();
    let seo_title = seo.title.clone().unwrap_or_else(|| title.to_owned());
    let description = seo.description.clone().unwrap_or_default();
    let text = strip_html(body);
    let lowered = text.to_lowercase();
    let words = text.split_whitespace().count();
    let lowered_body = body.to_lowercase();

    let occurrences = if keyword.is_empty() {
        0
    } else {
        lowered.matches(&keyword).count()
    };
    let keyword_words = keyword.split_whitespace().count().max(1);
    let density = if words == 0 {
        0.0
    } else {
        (occurrences * keyword_words) as f64 / words as f64 * 100.0
    };
    let intro: String = lowered.chars().take((lowered.chars().count() / 10).max(300)).collect();
    let has_keyword = !keyword.is_empty();
    let slug_keyword = keyword.replace(' ', "-");

    let links: Vec<&str> = lowered_body.split("href=").skip(1).collect();
    let external = links
        .iter()
        .filter(|link| link.trim_start_matches(['"', '\'']).starts_with("http"))
        .count();
    let internal = links.len() - external;

    let headings_have_keyword = has_keyword
        && ["<h2", "<h3", "<h4"].iter().any(|tag| {
            lowered_body.split(tag).skip(1).any(|rest| {
                rest.split("</h")
                    .next()
                    .is_some_and(|heading| heading.contains(&keyword))
            })
        });
    let images = lowered_body.matches("<img").count();
    let alts_have_keyword = has_keyword
        && lowered_body.split("alt=").skip(1).any(|rest| {
            rest.chars()
                .take(keyword.len() + 80)
                .collect::<String>()
                .contains(&keyword)
        });

    let title_length = seo_title.chars().count();
    let description_length = description.chars().count();

    let checks = [
        ("focus_keyword", 10, has_keyword, "Set a focus keyword."),
        (
            "keyword_in_title",
            15,
            has_keyword && seo_title.to_lowercase().contains(&keyword),
            "Use the focus keyword in the SEO title.",
        ),
        (
            "keyword_at_title_start",
            5,
            has_keyword
                && seo_title
                    .to_lowercase()
                    .find(&keyword)
                    .is_some_and(|at| at <= seo_title.len() / 2),
            "Put the focus keyword near the beginning of the SEO title.",
        ),
        (
            "keyword_in_description",
            10,
            has_keyword && description.to_lowercase().contains(&keyword),
            "Use the focus keyword in the meta description.",
        ),
        (
            "keyword_in_url",
            10,
            has_keyword && slug.to_lowercase().contains(&slug_keyword),
            "Use the focus keyword in the URL.",
        ),
        (
            "keyword_in_intro",
            10,
            has_keyword && intro.contains(&keyword),
            "Use the focus keyword at the beginning of the content.",
        ),
        (
            "keyword_in_content",
            5,
            occurrences > 0,
            "Use the focus keyword in the content.",
        ),
        (
            "keyword_density",
            5,
            (0.5..=2.5).contains(&density),
            "Keep keyword density between 0.5% and 2.5%.",
        ),
        (
            "keyword_in_subheading",
            5,
            headings_have_keyword,
            "Use the focus keyword in a subheading (H2, H3, or H4).",
        ),
        (
            "keyword_in_image_alt",
            3,
            images == 0 || alts_have_keyword,
            "Add an image whose alt text contains the focus keyword.",
        ),
        (
            "title_length",
            5,
            (15..=60).contains(&title_length),
            "Keep the SEO title between 15 and 60 characters.",
        ),
        (
            "description_length",
            5,
            (80..=160).contains(&description_length),
            "Keep the meta description between 80 and 160 characters.",
        ),
        ("content_length", 7, words >= 600, "Write at least 600 words."),
        ("internal_links", 3, internal > 0, "Link to other pages on your site."),
        ("external_links", 2, external > 0, "Link to an external resource."),
    ];

    let total: u32 = checks.iter().map(|check| check.1).sum();
    let earned: u32 = checks.iter().filter(|check| check.2).map(|check| check.1).sum();

    json!({
        "score": (f64::from(earned) / f64::from(total) * 100.0).round() as u32,
        "word_count": words,
        "keyword_density": (density * 100.0).round() / 100.0,
        "checks": checks.iter().map(|(id, weight, passed, advice)| json!({
            "id": id,
            "weight": weight,
            "passed": passed,
            "advice": advice,
        })).collect::<Vec<_>>(),
    })
}

pub fn strip_html(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;

    for character in html.chars() {
        match character {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(character),
            _ => {}
        }
    }

    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }

    let cut: String = text.chars().take(limit).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);

    format!("{}…", cut.trim_end_matches([',', '.', ';', ':']))
}

/// Tidies a rendered template: collapses whitespace and removes separators
/// left dangling by empty variables.
fn collapse(text: &str, separator: &str) -> String {
    let mut words: Vec<&str> = text.split_whitespace().collect();

    while words.first() == Some(&separator) {
        words.remove(0);
    }
    while words.last() == Some(&separator) {
        words.pop();
    }
    words.dedup_by(|next, previous| *next == separator && *previous == separator);

    words.join(" ")
}
