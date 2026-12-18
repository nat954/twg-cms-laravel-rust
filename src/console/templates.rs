use std::sync::Arc;

use laravel::console::{Console, command};

use crate::cms::sites::{self, Sites};
use crate::cms::templates::{self, Template};
use crate::models::User;

/// List the site templates that can start a site.
#[command("templates:list")]
pub async fn list(console: &mut Console) -> laravel::Result<()> {
    for template in templates::all() {
        console.line(format!("{}\t{}", template.slug, template.blueprint.name));
    }

    Ok(())
}

/// Add what a site template holds to a site. Anything the site already has is left alone.
#[command("templates:apply")]
pub async fn apply(
    /// The template's slug, such as `priority-plumbing`.
    template: String,
    /// The slug of the site to apply it to. Defaults to the first site.
    #[arg(long)]
    site: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let Some(template) = templates::find(&template) else {
        console.error(format!("There is no site template named {template}."));

        return Ok(());
    };

    let applied = match site {
        None => apply_here(template).await?,
        Some(slug) => {
            let found = laravel::resolve::<Sites>()
                .await?
                .all()
                .await?
                .iter()
                .find(|site| site.slug == slug)
                .cloned();
            let Some(site) = found else {
                console.error(format!("There is no site named {slug}."));

                return Ok(());
            };

            sites::within(Arc::clone(&site), apply_here(template)).await??
        }
    };

    console.info(format!(
        "Applied {}: {}",
        template.blueprint.name,
        serde_json::to_string(&applied)?
    ));

    Ok(())
}

async fn apply_here(template: &Template) -> laravel::Result<templates::Applied> {
    let Some(admin) = User::query()
        .filter(User::role.eq("administrator"))
        .order_by(User::id)
        .first()
        .await?
    else {
        return Err(laravel::Error::msg(
            "The site has no administrator yet. Run cms:install with an administrator first.",
        ));
    };

    templates::apply(template, admin.id).await
}
