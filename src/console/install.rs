use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::cms;
use crate::config::cms::Cms;
use crate::models::User;

/// Create the default roles and post types, and optionally an administrator.
///
/// The administrator's details fall back to `CMS_ADMIN_EMAIL`,
/// `CMS_ADMIN_PASSWORD`, and `CMS_ADMIN_NAME`.
#[command("cms:install")]
pub async fn install(
    /// The administrator's email address.
    #[arg(long)]
    email: Option<String>,
    /// The administrator's password.
    #[arg(long)]
    password: Option<String>,
    /// The administrator's name.
    #[arg(long)]
    name: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    cms::install::defaults().await?;
    console.info("Default roles, post types, and taxonomies are in place.");

    let config = laravel::config().section::<Cms>().clone();
    let name = name.or(config.admin_name).unwrap_or_else(|| "Administrator".to_owned());

    let (Some(email), Some(password)) = (email.or(config.admin_email), password.or(config.admin_password)) else {
        return Ok(());
    };
    let email = email.trim().to_lowercase();

    match User::first_where(User::email.eq(&email)).await? {
        Some(mut user) if user.role != "administrator" => {
            update!(user { role: "administrator" }).await?;
            console.info(format!("{email} is now an administrator."));
        }
        Some(_) => console.line(format!("{email} is already an administrator.")),
        None => {
            create!(User {
                name,
                email: &email,
                password: password.as_str(),
                role: "administrator",
                email_verified_at: laravel::now(),
            })
            .await?;
            console.info(format!("Created the administrator {email}."));
        }
    }

    Ok(())
}
