use laravel::console::{Console, command};

use crate::cms::sites::{self, NewSite, Sites};

/// Add a website to this install, with its own content, users, and settings.
#[command("sites:create")]
pub async fn create(
    /// A short name for the site: lowercase letters, numbers, and underscores.
    slug: String,
    /// The site's name. Defaults to the slug.
    #[arg(long)]
    name: Option<String>,
    /// A domain that reaches the site's admin and API. Repeat for several.
    #[arg(long = "domain", required = true)]
    domains: Vec<String>,
    /// Where the site's frontend lives. Defaults to the first domain.
    #[arg(long)]
    frontend_url: Option<String>,
    /// The site administrator's email address.
    #[arg(long)]
    email: String,
    /// The site administrator's password.
    #[arg(long)]
    password: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let site = sites::create(NewSite {
        name: name.unwrap_or_else(|| slug.clone()),
        slug,
        domains,
        frontend_url,
        admin_name: "Administrator".to_owned(),
        admin_email: email,
        admin_password: password,
    })
    .await?;

    console.info(format!("Created {} at {}.", site.name, site.domains.join(", ")));

    Ok(())
}

/// List the websites this install serves besides the first.
#[command("sites:list")]
pub async fn list(console: &mut Console) -> laravel::Result<()> {
    for site in laravel::resolve::<Sites>().await?.all().await?.iter() {
        console.line(format!(
            "{}\t{}\t{}{}{}",
            site.slug,
            site.name,
            site.domains.join(", "),
            match site.environment_of.as_deref() {
                Some("") => "\t(environment of the first site)".to_owned(),
                Some(master) => format!("\t(environment of {master})"),
                None => String::new(),
            },
            if site.active { "" } else { "\t(off)" }
        ));
    }

    Ok(())
}

/// Bring every site's tables up to date. Run after `migrate`.
#[command("sites:migrate")]
pub async fn migrate(console: &mut Console) -> laravel::Result<()> {
    let ran = sites::migrate_all().await?;

    console.info(format!("{ran} migrations ran across the other sites."));

    Ok(())
}
