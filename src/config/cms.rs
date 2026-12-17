use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Cms {
    /// Lets anyone read published content without an API key.
    #[env("CMS_PUBLIC_API", default = false)]
    pub public_api: bool,

    /// The address of the site's frontend, used for canonical URLs and sitemaps.
    #[env("CMS_FRONTEND_URL")]
    pub frontend_url: Option<String>,

    /// A URL that receives a POST whenever content changes, so a frontend can revalidate.
    #[env("CMS_REVALIDATE_WEBHOOK")]
    pub revalidate_webhook: Option<String>,

    /// Sent to the webhook as a bearer token.
    #[env("CMS_REVALIDATE_SECRET")]
    pub revalidate_secret: Option<String>,

    /// Also announces content changes on the `cms` WebSocket channel. Needs
    /// `BROADCAST_CONNECTION=reverb` and a running queue worker.
    #[env("CMS_BROADCAST", default = false)]
    pub broadcast: bool,

    /// Proxies whose `X-Forwarded-*` headers are believed, as comma-separated
    /// addresses or networks. `*` trusts whichever proxy calls the application.
    #[env("CMS_TRUSTED_PROXIES")]
    pub trusted_proxies: Option<String>,

    /// The administrator `cms:install` creates when the options are not given.
    #[env("CMS_ADMIN_EMAIL")]
    pub admin_email: Option<String>,

    #[env("CMS_ADMIN_PASSWORD")]
    pub admin_password: Option<String>,

    #[env("CMS_ADMIN_NAME")]
    pub admin_name: Option<String>,
}
