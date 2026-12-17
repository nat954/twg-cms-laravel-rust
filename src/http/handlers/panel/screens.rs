use laravel::inertia::{self, Page, props};

/// Every path below `/admin` loads the same application, which routes itself.
pub async fn show() -> Page {
    inertia::render("Admin/App", props! {})
}
