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

use crate::cms::install;
use crate::cms::settings::General;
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

/// The slug of the site whose content this request's site copies, when the
/// request is for an environment. Empty for the first site.
pub fn environment_of() -> Option<String> {
    CURRENT.try_with(|site| site.environment_of.clone()).ok().flatten()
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

/// Every site but the first, environments included, read from the first
/// site's tables wherever the caller is.
pub async fn registry() -> laravel::Result<Vec<Site>> {
    on_registry(Site::query().order_by(Site::name).get()).await
}

/// Runs `work` on the first site's tables, where the sites are registered.
pub async fn on_registry<T>(work: impl Future<Output = laravel::Result<T>>) -> laravel::Result<T> {
    let primary = laravel::config().database.default.clone();

    // Boxed so that a large piece of work is not copied up the stack by each wrapper.
    db::using_connection(primary, Box::pin(work)).await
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

/// The name of a site's schema, and of the connection that looks only at it.
pub fn connection_name(slug: &str) -> String {
    format!("site_{slug}")
}

/// Registers the site's connection: the default one, looking only at the site's schema.
pub async fn connect(site: &Site) -> laravel::Result<String> {
    let name = connection_name(&site.slug);
    let manager = laravel::resolve::<DatabaseManager>().await?;

    if !manager.connection_names().contains(&name) {
        // Built from the first site's connection, whichever site is asking.
        let config = db::connection(&laravel::config().database.default)?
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

    Ok(CURRENT
        .scope(site, db::using_connection(connection, Box::pin(work)))
        .await)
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
/// types, and an administrator. Call from the first site.
pub async fn create(new: NewSite) -> laravel::Result<Site> {
    let site = register(&new.slug, &new.name, &new.domains, new.frontend_url.clone(), None).await?;

    let built = within(Arc::new(site.clone()), async {
        install::defaults().await?;

        create!(User {
            name: &new.admin_name,
            email: new.admin_email.trim().to_lowercase(),
            password: new.admin_password.as_str(),
            role: "administrator",
            email_verified_at: laravel::now(),
        })
        .await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    if let Err(error) = built {
        destroy(site).await?;

        return Err(error);
    }

    Ok(site)
}

/// Registers a site and builds its schema with empty tables. Call on the
/// first site's tables.
pub async fn register(
    slug: &str,
    name: &str,
    domains: &[String],
    frontend_url: Option<String>,
    environment_of: Option<String>,
) -> laravel::Result<Site> {
    let simple = !slug.is_empty()
        && slug.len() <= 40
        && slug
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_');

    if !simple {
        invalid!(slug => "Use up to 40 lowercase letters, numbers, and underscores.");
    }
    if Site::query().filter(Site::slug.eq(slug)).exists().await? {
        invalid!(slug => "Another site or environment already uses this slug.");
    }

    let domains = claim_domains(domains, None).await?;

    let site = create!(Site {
        slug,
        name,
        domains,
        frontend_url,
        active: true,
        environment_of,
    })
    .await?;

    let connection = connect(&site).await?;
    db::connection(&connection)?
        .query(AssertSqlSafe(format!("CREATE SCHEMA IF NOT EXISTS \"{connection}\"")))
        .statement()
        .await?;

    if let Err(error) = within(Arc::new(site.clone()), db::migrate()).await? {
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

/// Deletes a site's registration, everything in its schema, and its uploads,
/// along with its environments. Call on the first site's tables.
pub async fn destroy(site: Site) -> laravel::Result<()> {
    if !site.is_environment() {
        for environment in Site::query().filter(Site::environment_of.eq(&site.slug)).get().await? {
            Box::pin(destroy(environment)).await?;
        }
    }

    storage::disk("public")?
        .delete_directory(&media_root(&site.slug))
        .await?;

    unregister(site).await
}

/// Deletes a site's registration and everything in its schema, leaving its uploads.
pub async fn unregister(site: Site) -> laravel::Result<()> {
    let connection = connect(&site).await?;

    db::connection(&connection)?
        .query(AssertSqlSafe(format!("DROP SCHEMA IF EXISTS \"{connection}\" CASCADE")))
        .statement()
        .await?;

    laravel::resolve::<DatabaseManager>()
        .await?
        .remove_connection(&connection);

    site.delete().await?;
    laravel::resolve::<Sites>().await?.forget();

    Ok(())
}
