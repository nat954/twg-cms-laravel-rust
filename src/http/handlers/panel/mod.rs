//! The browser admin: one Inertia application that draws every screen itself
//! and reads and writes through the management API under `/admin/api`.

pub mod login;
pub mod screens;
pub mod site_visits;

use laravel::inertia::{self, Page, props};

#[laravel::auth::page(home)]
pub async fn show() -> Page {
    inertia::render("Admin/App", props! {})
}
