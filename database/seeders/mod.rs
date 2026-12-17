use laravel::db::seeder;
use laravel::model::create;

use crate::cms::install;
use crate::models::User;

/// The roles and post types every site starts with.
#[seeder(without_events)]
pub async fn defaults() -> laravel::Result<()> {
    install::defaults().await
}

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    install::defaults().await?;

    create!(User::factory() {
        name: "Admin",
        email: "admin@example.com",
        role: "administrator",
    })
    .await?;

    Ok(())
}
