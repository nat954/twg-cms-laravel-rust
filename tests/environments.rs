use app::models::User;
use app::testing::token_for;
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

const PASSWORD: &str = "a-long-enough-password";

/// A site and its environments live in real schemas that outlive the test's
/// transaction, so each test names its own site and deletes it at the end.
struct Master {
    slug: String,
    domain: String,
    /// The first site's administrator, who adds and deletes the master.
    network: String,
    /// The master's own administrator.
    owner: String,
}

/// The harness gives every connection a transaction of its own that it never
/// commits, so one site's connection cannot see what another's wrote. Outside
/// tests they commit as they go. This commits what the master's and its
/// staging's connections hold, which lets a test carry on as if they had.
async fn settle(master: &Master) -> laravel::Result<()> {
    let manager = laravel::resolve::<laravel::db::DatabaseManager>().await?;

    for slug in [master.slug.clone(), master.staging_slug()] {
        let name = format!("site_{slug}");

        if manager.connection_names().contains(&name) {
            let connection = laravel::db::connection(&name)?;
            // The savepoint is the one the harness expects to find on its connection.
            connection
                .query("COMMIT; BEGIN; SAVEPOINT laravel_checkout")
                .unprepared()
                .await?;
        }
    }

    Ok(())
}

async fn sign_in(app: &Application, domain: &str, email: &str) -> String {
    app.post("/api/v1/auth/login")
        .header("host", domain)
        .json(json!({ "email": email, "password": PASSWORD }))
        .await
        .assert_ok()
        .json()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn master(app: &Application) -> laravel::Result<Master> {
    let admin = User::factory().administrator().create().await?;
    let network = token_for(&admin).await?;
    let slug = format!("t_{}", laravel::str::random(10).to_lowercase());
    let domain = format!("{}.example.test", slug.replace('_', "-"));

    app.put("/api/v1/admin/settings")
        .token(&network)
        .json(json!({ "settings": { "site_name": "First Site", "multisite": true } }))
        .await
        .assert_ok();
    app.post("/api/v1/admin/sites")
        .token(&network)
        .json(json!({
            "name": "Farm",
            "slug": slug,
            "domains": [domain],
            "admin_name": "Owner",
            "admin_email": "owner@farm.test",
            "admin_password": PASSWORD,
        }))
        .await
        .assert_created();

    let owner = sign_in(app, &domain, "owner@farm.test").await;

    Ok(Master {
        slug,
        domain,
        network,
        owner,
    })
}

impl Master {
    fn staging_slug(&self) -> String {
        format!("{}_staging", self.slug)
    }

    fn staging_domain(&self) -> String {
        format!("staging-{}", self.domain)
    }

    async fn add_staging(&self, app: &Application) {
        app.post("/api/v1/admin/environments")
            .header("host", &self.domain)
            .token(&self.owner)
            .json(json!({ "name": "Staging", "domains": [self.staging_domain()] }))
            .await
            .assert_created()
            .assert_json_path("data.slug", self.staging_slug().as_str())
            .assert_json_path("data.environment_of", self.slug.as_str());
    }

    async fn page(&self, app: &Application, domain: &str, token: &str, title: &str) -> u64 {
        app.post("/api/v1/admin/entries")
            .header("host", domain)
            .token(token)
            .json(json!({ "post_type": "page", "title": title, "status": "published" }))
            .await
            .assert_created()
            .json()["data"]["id"]
            .as_u64()
            .unwrap()
    }

    async fn titles(&self, app: &Application, domain: &str, token: &str) -> Vec<String> {
        let mut titles: Vec<String> = app
            .get("/api/v1/entries/page")
            .header("host", domain)
            .token(token)
            .await
            .assert_ok()
            .json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|page| page["title"].as_str().unwrap().to_owned())
            .collect();
        titles.sort();

        titles
    }

    async fn delete(self, app: &Application) {
        app.delete(format!("/api/v1/admin/sites/{0}?confirm={0}", self.slug))
            .token(&self.network)
            .await
            .assert_no_content();
    }
}

#[laravel::test]
async fn an_environment_starts_as_a_copy_and_is_edited_apart(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let master = master(&app).await?;
    let staging = master.staging_domain();

    settle(&master).await?;
    master.page(&app, &master.domain, &master.owner, "Home").await;
    settle(&master).await?;
    master.add_staging(&app).await;

    // The master's users came along, so its administrator signs in to the copy.
    let owner = sign_in(&app, &staging, "owner@farm.test").await;
    assert_eq!(master.titles(&app, &staging, &owner).await, ["Home"]);

    settle(&master).await?;
    master.page(&app, &staging, &owner, "Draft Idea").await;
    settle(&master).await?;
    master.page(&app, &master.domain, &master.owner, "Live News").await;

    assert_eq!(master.titles(&app, &staging, &owner).await, ["Draft Idea", "Home"]);
    assert_eq!(
        master.titles(&app, &master.domain, &master.owner).await,
        ["Home", "Live News"]
    );

    settle(&master).await?;
    app.get("/api/v1/admin/environments")
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_ok()
        .assert_json_path("data.master.slug", master.slug.as_str())
        .assert_json_count_at("data.environments", 1)
        .assert_json_path("data.environments.0.edited", true)
        .assert_json_path("data.environments.0.behind", true);

    // Environments are not sites to manage, and do not manage each other.
    settle(&master).await?;
    app.get("/api/v1/admin/sites")
        .token(&master.network)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);
    settle(&master).await?;
    app.post("/api/v1/admin/environments")
        .header("host", &staging)
        .token(&owner)
        .json(json!({ "name": "Deeper", "domains": ["deeper.example.test"] }))
        .await
        .assert_not_found();

    // Whoever manages environments on the master is handed a pass into them.
    let link = app
        .post("/api/v1/admin/site-visits")
        .header("host", &master.domain)
        .token(&master.owner)
        .json(json!({ "site": master.staging_slug() }))
        .await
        .assert_ok()
        .json()["url"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(link.contains(&staging));

    settle(&master).await?;
    app.delete(format!("/api/v1/admin/environments/{}", master.staging_slug()))
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_no_content();
    assert_eq!(
        master.titles(&app, &master.domain, &master.owner).await,
        ["Home", "Live News"]
    );

    settle(&master).await?;
    master.delete(&app).await;

    Ok(())
}

#[laravel::test]
async fn syncing_replaces_an_environments_content_but_keeps_its_users(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let master = master(&app).await?;
    let staging = master.staging_domain();

    settle(&master).await?;
    master.page(&app, &master.domain, &master.owner, "Home").await;
    settle(&master).await?;
    master.add_staging(&app).await;
    let owner = sign_in(&app, &staging, "owner@farm.test").await;

    settle(&master).await?;
    app.post("/api/v1/admin/users")
        .header("host", &staging)
        .token(&owner)
        .json(json!({ "name": "Tester", "email": "tester@farm.test", "password": PASSWORD, "role": "editor" }))
        .await
        .assert_created();

    settle(&master).await?;
    master.page(&app, &staging, &owner, "Experiment").await;
    settle(&master).await?;
    master.page(&app, &master.domain, &master.owner, "Live News").await;

    settle(&master).await?;
    app.post(format!("/api/v1/admin/environments/{}/sync", master.staging_slug()))
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_ok();

    assert_eq!(master.titles(&app, &staging, &owner).await, ["Home", "Live News"]);

    // The tester exists only on the staging, before and after the sync.
    sign_in(&app, &staging, "tester@farm.test").await;
    settle(&master).await?;
    app.post("/api/v1/auth/login")
        .header("host", &master.domain)
        .json(json!({ "email": "tester@farm.test", "password": PASSWORD }))
        .await
        .assert_invalid(&["email"]);

    settle(&master).await?;
    app.get("/api/v1/admin/environments")
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_json_path("data.environments.0.edited", false)
        .assert_json_path("data.environments.0.behind", false);

    settle(&master).await?;
    master.delete(&app).await;

    Ok(())
}

#[laravel::test]
async fn an_environments_edits_go_live_when_the_master_approves(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let master = master(&app).await?;
    let staging = master.staging_domain();
    let push = format!("/api/v1/admin/environments/{}/push", master.staging_slug());

    settle(&master).await?;
    master.page(&app, &master.domain, &master.owner, "Home").await;
    settle(&master).await?;
    master.add_staging(&app).await;
    let owner = sign_in(&app, &staging, "owner@farm.test").await;

    settle(&master).await?;
    app.post("/api/v1/admin/users")
        .header("host", &staging)
        .token(&owner)
        .json(json!({ "name": "Tester", "email": "tester@farm.test", "password": PASSWORD, "role": "editor" }))
        .await
        .assert_created();
    let tester = sign_in(&app, &staging, "tester@farm.test").await;

    settle(&master).await?;
    master.page(&app, &staging, &tester, "New Offer").await;

    // An editor asks; pushing is not theirs to do.
    settle(&master).await?;
    app.post("/api/v1/admin/push-request")
        .header("host", &staging)
        .token(&tester)
        .json(json!({ "note": "The new offer page is ready." }))
        .await
        .assert_no_content();
    settle(&master).await?;
    app.post(&push)
        .header("host", &staging)
        .token(&tester)
        .await
        .assert_forbidden();
    settle(&master).await?;
    app.post("/api/v1/admin/push-request")
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_invalid(&["environment"]);

    settle(&master).await?;
    app.get("/api/v1/admin/environments")
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_json_path("data.environments.0.push_request.note", "The new offer page is ready.")
        .assert_json_path("data.environments.0.push_request.by", "Tester (tester@farm.test)")
        .assert_json_path("data.environments.0.behind", false);

    settle(&master).await?;
    app.post(&push)
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_ok();

    assert_eq!(
        master.titles(&app, &master.domain, &master.owner).await,
        ["Home", "New Offer"]
    );

    // The tester has no account on the master, so their page arrives without an author.
    let pages = app
        .get("/api/v1/admin/entries?post_type=page")
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_ok()
        .json();
    let pages = pages["data"].as_array().unwrap();
    let author_of = |title: &str| pages.iter().find(|page| page["title"] == title).unwrap()["author"].clone();
    assert_eq!(author_of("Home")["name"], "Owner");
    assert!(author_of("New Offer").is_null());

    settle(&master).await?;
    app.get("/api/v1/admin/environments")
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_json_path("data.environments.0.push_request", json!(null))
        .assert_json_path("data.environments.0.edited", false);

    // New pages on the master keep counting from where the push left off.
    settle(&master).await?;
    master.page(&app, &master.domain, &master.owner, "Live News").await;

    // The master has now moved on, so pushing the staging would undo that.
    settle(&master).await?;
    master.page(&app, &staging, &owner, "Another Offer").await;
    settle(&master).await?;
    app.post(&push)
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_status(409);
    settle(&master).await?;
    app.post(&push)
        .header("host", &master.domain)
        .token(&master.owner)
        .json(json!({ "overwrite": true }))
        .await
        .assert_ok();

    assert_eq!(
        master.titles(&app, &master.domain, &master.owner).await,
        ["Another Offer", "Home", "New Offer"]
    );

    settle(&master).await?;
    master.delete(&app).await;

    Ok(())
}

#[laravel::test]
async fn copies_share_uploads_until_the_last_one_lets_go(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let master = master(&app).await?;
    let staging = master.staging_domain();

    let upload = async |domain: &str, token: &str, name: &str| {
        let media = app
            .post("/api/v1/admin/media")
            .header("host", domain)
            .token(token)
            .attach("file", Attachment::fake_image(name, 40, 40))
            .await
            .assert_created()
            .json();
        let url = media["data"]["url"].as_str().unwrap();

        (
            media["data"]["id"].as_u64().unwrap(),
            url[url.find("sites/").unwrap()..].to_owned(),
        )
    };

    let (barn, barn_file) = upload(&master.domain, &master.owner, "barn.png").await;
    settle(&master).await?;
    master.add_staging(&app).await;
    let owner = sign_in(&app, &staging, "owner@farm.test").await;
    let (_, field_file) = upload(&staging, &owner, "field.png").await;

    // Deleting the staging's record leaves the file the master still shows.
    settle(&master).await?;
    app.delete(format!("/api/v1/admin/media/{barn}"))
        .header("host", &staging)
        .token(&owner)
        .await
        .assert_no_content();
    disk.assert_exists(&barn_file).await;

    // Once pushed, the master no longer shows it either, and it shows the staging's upload.
    settle(&master).await?;
    app.post(format!("/api/v1/admin/environments/{}/push", master.staging_slug()))
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_ok();
    disk.assert_missing(&barn_file).await;
    disk.assert_exists(&field_file).await;

    // The master keeps that upload when the staging is deleted.
    settle(&master).await?;
    app.delete(format!("/api/v1/admin/environments/{}", master.staging_slug()))
        .header("host", &master.domain)
        .token(&master.owner)
        .await
        .assert_no_content();
    disk.assert_exists(&field_file).await;

    settle(&master).await?;
    master.delete(&app).await;

    Ok(())
}
