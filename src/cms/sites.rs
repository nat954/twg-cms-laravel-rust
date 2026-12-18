//! Many websites on one install. The first site lives in the database's
//! default schema, as a single-site install always has. Every other site gets
//! a schema of its own with the same tables, and a request is pointed at it by
//! the domain it arrives on. Nothing a handler queries can cross from one site
//! to another, because the whole request runs on that site's connection.

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use laravel::container::singleton;
use laravel::db::{self, AssertSqlSafe, DatabaseManager};
use laravel::model::create;
use laravel::storage;
use laravel::validation::invalid;

use crate::cms::settings::General;
use crate::cms::{install, templates};
use crate::models::{Site, User};

const REMEMBERED_FOR: Duration = Duration::from_secs(30);

tokio::task_local! {
    static CURRENT: Arc<Site>;
}

/// The slug of the site this request is for. Empty for the first site.
pub fn current() -> String {
    CURRENT.try_with(|site| site.slug.clone()).unwrap_or_default()
}

pub fn is_primary() -> bool {
    CURRENT.try_with(|_| ()).is_err()
}

/// Where the current site's frontend lives, when it is not the first site.
pub fn frontend_url() -> Option<String> {
    CURRENT
        .try_with(|site| {
            site.frontend_url
                .clone()
                .filter(|url| !url.is_empty())
                .or_else(|| site.domains.first().map(|domain| format!("https://{domain}")))
        })
        .ok()
        .flatten()
}

type Known = Arc<Vec<Arc<Site>>>;

/// The registry of sites, remembered for a moment so that finding a request's
/// site rarely takes a query.
#[derive(Default)]
pub struct Sites {
    known: RwLock<Option<(Instant, Known)>>,
}

#[singleton]
async fn sites() -> laravel::Result<Sites> {
    Ok(Sites::default())
}

/// Whether the first site has managing other sites switched on.
pub async fn managed() -> laravel::Result<bool> {
    let primary = laravel::config().database.default.clone();

    Ok(db::using_connection(primary, General::read()).await?.multisite)
}

/// Every site but the first, read from the first site's tables wherever the caller is.
pub async fn registry() -> laravel::Result<Vec<Site>> {
    let primary = laravel::config().database.default.clone();

    db::using_connection(primary, Site::query().order_by(Site::name).get()).await
}

impl Sites {
    /// Every site but the first. Call from outside any site's scope.
    pub async fn all(&self) -> laravel::Result<Known> {
        if let Some((loaded_at, sites)) = self.known.read().expect("sites lock").as_ref()
            && loaded_at.elapsed() < REMEMBERED_FOR
        {
            return Ok(sites.clone());
        }

        let sites: Vec<Arc<Site>> = Site::query()
            .order_by(Site::id)
            .get()
            .await?
            .into_iter()
            .map(Arc::new)
            .collect();
        let sites = Arc::new(sites);

        *self.known.write().expect("sites lock") = Some((Instant::now(), sites.clone()));

        Ok(sites)
    }

    pub async fn for_host(&self, host: &str) -> laravel::Result<Option<Arc<Site>>> {
        Ok(self.all().await?.iter().find(|site| site.answers(host)).cloned())
    }

    pub fn forget(&self) {
        *self.known.write().expect("sites lock") = None;
    }
}

fn connection_name(slug: &str) -> String {
    format!("site_{slug}")
}

/// Registers the site's connection: the default one, looking only at the site's schema.
async fn connect(site: &Site) -> laravel::Result<String> {
    let name = connection_name(&site.slug);
    let manager = laravel::resolve::<DatabaseManager>().await?;

    if !manager.connection_names().contains(&name) {
        let config = db::default_connection()?
            .configuration()
            .clone()
            .initialize(AssertSqlSafe(format!("SET search_path TO \"{name}\"")));

        manager.add_connection(&name, config);
    }

    Ok(name)
}

/// Runs `work` as the given site: on its connection, and knowing its name.
/// Call from outside any site's scope.
pub async fn within<T>(site: Arc<Site>, work: impl Future<Output = T>) -> laravel::Result<T> {
    let connection = connect(&site).await?;

    Ok(CURRENT.scope(site, db::using_connection(connection, work)).await)
}

/// The site this request is for, to hand to work that outlives the request.
/// `None` for the first site.
pub fn here() -> Option<Arc<Site>> {
    CURRENT.try_with(Arc::clone).ok()
}

/// Runs `work` as the site [`here`] returned, such as from a streamed
/// response, which is written after the request's own scope has ended.
pub async fn resuming<T>(site: Option<Arc<Site>>, work: impl Future<Output = T>) -> laravel::Result<T> {
    match site {
        Some(site) => within(site, work).await,
        None => Ok(work.await),
    }
}

/// Runs `work` for the first site and then for every active site.
pub async fn each(work: impl AsyncFn() -> laravel::Result<()>) -> laravel::Result<()> {
    work().await?;

    for site in laravel::resolve::<Sites>().await?.all().await?.iter() {
        if site.active {
            within(site.clone(), work()).await??;
        }
    }

    Ok(())
}

pub struct NewSite {
    pub slug: String,
    pub name: String,
    pub domains: Vec<String>,
    pub frontend_url: Option<String>,
    pub admin_name: String,
    pub admin_email: String,
    pub admin_password: String,
    /// The slug of a site template to start the site from.
    pub template: Option<String>,
}

/// Lowercases hosts, drops blanks, and refuses one another site already answers to.
pub async fn claim_domains(domains: &[String], keeping: Option<u64>) -> laravel::Result<Vec<String>> {
    let mut claimed: Vec<String> = Vec::new();

    for domain in domains {
        let domain = domain.trim().trim_end_matches('.').to_lowercase();

        if domain.is_empty() || claimed.contains(&domain) {
            continue;
        }

        let plain = domain
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '-'));
        if !plain || !domain.contains('.') {
            invalid!(domains => format!("`{domain}` is not a domain name. Leave out https:// and any path."));
        }

        claimed.push(domain);
    }

    for other in Site::query()
        .filter(Site::id.ne(keeping.unwrap_or_default()))
        .get()
        .await?
    {
        if let Some(taken) = claimed.iter().find(|domain| other.answers(domain)) {
            invalid!(domains => format!("`{taken}` already belongs to the site {}.", other.name));
        }
    }

    Ok(claimed)
}

/// Registers a site, builds its schema, and gives it the default roles, post
/// types, an administrator, and the template it was asked to start from.
/// Call from the first site.
pub async fn create(new: NewSite) -> laravel::Result<Site> {
    let simple = !new.slug.is_empty()
        && new.slug.len() <= 40
        && new
            .slug
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_');

    if !simple {
        invalid!(slug => "Use up to 40 lowercase letters, numbers, and underscores.");
    }
    if Site::query().filter(Site::slug.eq(&new.slug)).exists().await? {
        invalid!(slug => "Another site already uses this slug.");
    }

    let template = match new.template.as_deref().filter(|slug| !slug.is_empty()) {
        Some(slug) => match templates::find(slug) {
            Some(template) => Some(template),
            None => invalid!(template => "There is no site template with this name."),
        },
        None => None,
    };
    let domains = claim_domains(&new.domains, None).await?;

    let site = create!(Site {
        slug: &new.slug,
        name: &new.name,
        domains,
        frontend_url: new.frontend_url.clone(),
        active: true,
    })
    .await?;

    let connection = connect(&site).await?;
    db::connection(&connection)?
        .query(AssertSqlSafe(format!("CREATE SCHEMA IF NOT EXISTS \"{connection}\"")))
        .statement()
        .await?;

    let built = within(Arc::new(site.clone()), async {
        db::migrate().await?;
        install::defaults().await?;

        let admin = create!(User {
            name: &new.admin_name,
            email: new.admin_email.trim().to_lowercase(),
            password: new.admin_password.as_str(),
            role: "administrator",
            email_verified_at: laravel::now(),
        })
        .await?;

        if let Some(template) = template {
            templates::apply(template, admin.id).await?;
        }

        Ok::<_, laravel::Error>(())
    })
    .await?;

    if let Err(error) = built {
        destroy(site).await?;

        return Err(error);
    }

    laravel::resolve::<Sites>().await?.forget();

    Ok(site)
}

/// Brings every site's tables up to date. Returns how many migrations ran.
pub async fn migrate_all() -> laravel::Result<usize> {
    let mut ran = 0;

    for site in laravel::resolve::<Sites>().await?.all().await?.iter() {
        ran += within(site.clone(), db::migrate()).await??;
    }

    Ok(ran)
}

/// The folder a site's uploads are kept in, on the `public` disk.
pub fn media_root(slug: &str) -> String {
    format!("sites/{slug}")
}

/// Deletes a site's registration, everything in its schema, and its uploads.
pub async fn destroy(site: Site) -> laravel::Result<()> {
    let connection = connect(&site).await?;

    db::connection(&connection)?
        .query(AssertSqlSafe(format!("DROP SCHEMA IF EXISTS \"{connection}\" CASCADE")))
        .statement()
        .await?;

    laravel::resolve::<DatabaseManager>()
        .await?
        .remove_connection(&connection);

    storage::disk("public")?
        .delete_directory(&media_root(&site.slug))
        .await?;

    site.delete().await?;
    laravel::resolve::<Sites>().await?.forget();

    Ok(())
}
