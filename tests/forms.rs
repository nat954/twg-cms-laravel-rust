use app::models::{FormEntry, FormEntryStatus, User};
use app::testing::{content_key_for, token_for};
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

use app::cms::forms::notifications::FormNotification;

fn contact_form() -> Value {
    json!({
        "title": "Contact Us",
        "fields": [
            { "type": "name", "label": "Your name", "required": true },
            { "type": "email", "label": "Email", "required": true },
            { "type": "select", "label": "Topic", "choices": ["Sales", "Support"], "required": true },
            {
                "type": "text", "label": "Order number", "required": true,
                "pattern": "[A-Z]{2}[0-9]{4}", "pattern_message": "Order numbers look like AB1234.",
                "conditions": { "action": "show", "match": "all", "rules": [
                    { "field": "topic", "operator": "is", "value": "Support" },
                ] },
            },
            { "type": "textarea", "label": "Message", "required": true, "max_length": 500 },
            { "type": "consent", "label": "I agree to be contacted", "required": true },
        ],
        "settings": {
            "submit_label": "Send",
            "confirmations": [
                { "name": "Support", "type": "redirect", "url": "/support/thanks?name={your_name}",
                  "conditions": { "rules": [{ "field": "topic", "operator": "is", "value": "Support" }] } },
                { "name": "Default", "type": "message", "message": "Thanks {your_name}, we got your message about {topic}." },
            ],
            "notifications": [
                { "name": "Team", "to": "team@example.com", "subject": "New {topic} enquiry", "message": "{all_fields}", "reply_to": "{email}" },
                { "name": "Visitor", "to": "{email}", "subject": "We got your message", "message": "Hi {your_name}" },
            ],
        },
    })
}

async fn create_form(app: &Application, token: &str, form: Value) -> Value {
    app.post("/api/v1/admin/forms")
        .token(token)
        .json(form)
        .await
        .assert_created()
        .json()["data"]
        .clone()
}

fn good_answers() -> Value {
    json!({
        "your_name": { "first": "Ana", "last": "Ruiz" },
        "email": "ana@example.com",
        "topic": "Sales",
        "message": "Do you deliver to Otago?",
        "i_agree_to_be_contacted": "1",
    })
}

#[laravel::test]
async fn forms_are_built_with_names_ids_and_a_notification_to_their_author(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;

    let form = app
        .post("/api/v1/admin/forms")
        .token(&token)
        .json(json!({
            "title": "Quote Request",
            "fields": [
                { "type": "text", "label": "Company name" },
                { "type": "page", "label": "Details" },
                { "type": "radio", "label": "Budget", "choices": [{ "value": "low", "label": "Under $5k" }] },
            ],
        }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "quote-request")
        .assert_json_path("data.fields.0.name", "company_name")
        .assert_json_path("data.fields.1.name", "")
        .assert_json_path("data.fields.2.name", "budget")
        .assert_json_path("data.settings.notifications.0.to", admin.email.as_str())
        .assert_json_path("data.settings.confirmations.0.type", "message")
        .assert_json_path("data.entries_count", 0)
        .json();

    assert_eq!(form["data"]["fields"][0]["id"].as_str().unwrap().len(), 8);

    app.post("/api/v1/admin/forms")
        .token(&token)
        .json(json!({
            "title": "Broken",
            "fields": [
                { "type": "text", "label": "Name" },
                { "type": "text", "label": "Name" },
                { "type": "checkbox", "label": "Extras" },
                { "type": "text", "label": "Other", "conditions": { "rules": [{ "field": "nope", "value": "x" }] } },
            ],
        }))
        .await
        .assert_invalid(&["fields.1.name", "fields.2.choices", "fields.3.conditions.rules.0.field"]);

    let id = form["data"]["id"].as_u64().unwrap();
    app.post(format!("/api/v1/admin/forms/{id}/copies"))
        .token(&token)
        .await
        .assert_created()
        .assert_json_path("data.slug", "quote-request-copy")
        .assert_json_path("data.active", false)
        .assert_json_count_at("data.fields", 3);

    Ok(())
}

#[laravel::test]
async fn frontends_fetch_a_definition_without_private_settings(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;

    create_form(
        &app,
        &token,
        json!({
            "title": "Survey",
            "fields": [
                { "type": "text", "label": "First" },
                { "type": "page", "label": "Second page", "next_label": "On we go" },
                { "type": "address", "label": "Where" },
            ],
        }),
    )
    .await;

    app.get("/api/v1/forms/survey").await.assert_unauthorized();

    let definition = app
        .get("/api/v1/forms/survey")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.open", true)
        .assert_json_count_at("data.fields", 2)
        .assert_json_path("data.fields.0.page", 1)
        .assert_json_path("data.fields.1.page", 2)
        .assert_json_path("data.fields.1.parts.0.name", "street")
        .assert_json_count_at("data.pages", 2)
        .assert_json_path("data.pages.1.title", "Second page")
        .assert_json_path("data.pages.1.next_label", "On we go")
        .assert_json_path("data.spam.honeypot", "website_url")
        .assert_json_missing_path("data.settings")
        .json();

    assert!(definition["data"]["spam"]["token"].as_str().is_some());
    assert!(
        definition["data"]["submit_url"]
            .as_str()
            .unwrap()
            .ends_with("/api/v1/forms/survey/submissions")
    );

    Ok(())
}

#[laravel::test]
async fn submissions_are_checked_kept_and_emailed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let form = create_form(&app, &token, contact_form()).await;

    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": { "email": "not an email", "topic": "Other" } }))
        .await
        .assert_invalid(&[
            "fields.your_name.first",
            "fields.your_name.last",
            "fields.email",
            "fields.topic",
            "fields.message",
            "fields.i_agree_to_be_contacted",
        ])
        .assert_valid(&["fields.order_number"]);

    let mut support = good_answers();
    support["topic"] = json!("Support");
    support["order_number"] = json!("12");
    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": support }))
        .await
        .assert_invalid_messages(&[("fields.order_number", "look like AB1234")]);
    mail.assert_nothing_sent();

    let mut answers = good_answers();
    answers["order_number"] = json!("hidden fields are not kept");
    let sent = app
        .post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": answers, "source_url": "https://example.com/contact" }))
        .await
        .assert_created()
        .assert_json_path("data.confirmation.type", "message")
        .assert_json_path(
            "data.confirmation.message",
            "Thanks Ana Ruiz, we got your message about Sales.",
        )
        .json();

    let entry = FormEntry::find_or_fail(sent["data"]["entry_id"].as_u64().unwrap()).await?;
    assert_eq!(entry.form_id, form["id"].as_u64().unwrap());
    assert_eq!(entry.status, FormEntryStatus::Active);
    assert_eq!(entry.values["email"], "ana@example.com");
    assert_eq!(entry.values["your_name"]["last"], "Ruiz");
    assert_eq!(entry.values["i_agree_to_be_contacted"], true);
    assert!(entry.values.get("order_number").is_none());
    assert_eq!(entry.source_url.as_deref(), Some("https://example.com/contact"));
    assert_eq!(entry.ip.as_deref(), Some("127.0.0.1"));

    mail.assert_sent_times::<FormNotification>(2);
    mail.assert_sent_where::<FormNotification>(|sent| {
        sent.has_to("team@example.com")
            && sent.subject() == "New Sales enquiry"
            && sent
                .html()
                .is_some_and(|html| html.contains("Do you deliver to Otago?"))
            && sent.text().is_some_and(|text| text.contains("Topic: Sales"))
    });
    mail.assert_sent_to::<FormNotification>("ana@example.com");

    support["order_number"] = json!("AB1234");
    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": support }))
        .await
        .assert_created()
        .assert_json_path("data.confirmation.type", "redirect")
        .assert_json_path("data.confirmation.url", "/support/thanks?name=Ana%20Ruiz");

    Ok(())
}

#[laravel::test]
async fn markup_in_answers_is_escaped_in_emails(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    create_form(&app, &token, contact_form()).await;

    let mut answers = good_answers();
    answers["message"] = json!("<script>alert(1)</script>");
    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": answers }))
        .await
        .assert_created();

    mail.assert_sent_where::<FormNotification>(|sent| {
        sent.has_to("team@example.com")
            && sent
                .html()
                .is_some_and(|html| !html.contains("<script>") && html.contains("&lt;script&gt;"))
    });

    Ok(())
}

#[laravel::test]
async fn bots_are_told_they_succeeded_but_their_entries_are_spam(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;
    let mut form = contact_form();
    form["settings"]["min_seconds"] = json!(5);
    let form = create_form(&app, &token, form).await;
    let id = form["id"].as_u64().unwrap();

    let definition = app.get("/api/v1/forms/contact-us").token(&key).await.json();
    let spam_token = definition["data"]["spam"]["token"].as_str().unwrap().to_owned();

    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": good_answers(), "website_url": "http://spam.example", "token": spam_token }))
        .await
        .assert_created()
        .assert_json_path("data.entry_id", Value::Null)
        .assert_json_path("data.confirmation.type", "message");

    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": good_answers(), "token": spam_token }))
        .await
        .assert_created();

    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": good_answers() }))
        .await
        .assert_created();

    mail.assert_nothing_sent();
    let spam = FormEntry::query()
        .filter(FormEntry::form_id.eq(id))
        .filter(FormEntry::status.eq(FormEntryStatus::Spam))
        .count()
        .await?;
    assert_eq!(spam, 3);

    app.travel(10.seconds());
    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": good_answers(), "token": spam_token }))
        .await
        .assert_created();
    mail.assert_sent_times::<FormNotification>(2);

    app.get(format!("/api/v1/admin/forms/{id}/entries?status=spam"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 3);

    Ok(())
}

#[laravel::test]
async fn multi_page_forms_check_one_page_at_a_time(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    create_form(
        &app,
        &token,
        json!({
            "title": "Application",
            "fields": [
                { "type": "text", "label": "Full name", "required": true },
                { "type": "page", "label": "Experience" },
                { "type": "number", "label": "Years", "required": true, "min": 0, "max": 60 },
                { "type": "page", "label": "Licence",
                  "conditions": { "rules": [{ "field": "years", "operator": "greater_than", "value": "2" }] } },
                { "type": "text", "label": "Licence number", "required": true },
            ],
        }),
    )
    .await;

    app.post("/api/v1/forms/application/validation")
        .json(json!({ "page": 1, "fields": { "full_name": "Sam" } }))
        .await
        .assert_ok()
        .assert_json_path("data.valid", true);

    app.post("/api/v1/forms/application/validation")
        .json(json!({ "page": 2, "fields": { "years": "99" } }))
        .await
        .assert_invalid_messages(&[("fields.years", "at most 60")]);

    app.post("/api/v1/forms/application/submissions")
        .json(json!({ "fields": { "full_name": "Sam", "years": "1" } }))
        .await
        .assert_created();

    app.post("/api/v1/forms/application/submissions")
        .json(json!({ "fields": { "full_name": "Sam", "years": "5" } }))
        .await
        .assert_invalid(&["fields.licence_number"]);

    Ok(())
}

#[laravel::test]
async fn uploads_are_kept_privately_and_downloaded_from_the_admin(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    create_form(
        &app,
        &token,
        json!({
            "title": "Careers",
            "fields": [
                { "type": "text", "label": "Name", "required": true },
                { "type": "file", "label": "CV", "required": true, "allowed_extensions": ["pdf", ".PNG"], "max_file_size": 1 },
            ],
        }),
    )
    .await;

    app.post("/api/v1/forms/careers/submissions")
        .form([("fields[name]", "Kim")])
        .attach("files[cv][]", Attachment::fake("cv.exe", 4))
        .await
        .assert_invalid_messages(&[("fields.cv", "not a type of file")]);

    app.post("/api/v1/forms/careers/submissions")
        .form([("fields[name]", "Kim")])
        .attach("files[cv][]", Attachment::fake("cv.pdf", 2_000))
        .await
        .assert_invalid_messages(&[("fields.cv", "larger than the 1 MB")]);

    let sent = app
        .post("/api/v1/forms/careers/submissions")
        .form([("fields[name]", "Kim")])
        .attach("files[cv][]", Attachment::fake_image("portfolio.png", 20, 20))
        .await
        .assert_created()
        .json();

    let id = sent["data"]["entry_id"].as_u64().unwrap();
    let entry = FormEntry::find_or_fail(id).await?;
    assert_eq!(entry.values["name"], "Kim");
    assert_eq!(entry.values["cv"][0]["name"], "portfolio.png");
    let path = entry.values["cv"][0]["path"].as_str().unwrap().to_owned();
    disk.assert_exists(&path).await;

    app.get(format!("/api/v1/admin/form-entries/{id}/files/cv/0"))
        .token(&token)
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "portfolio.png");

    app.delete(format!("/api/v1/admin/form-entries/{id}"))
        .token(&token)
        .await
        .assert_no_content();
    disk.assert_missing(&path).await;

    Ok(())
}

#[laravel::test]
async fn entries_are_read_starred_searched_and_exported(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let form = create_form(&app, &token, contact_form()).await;
    let form_id = form["id"].as_u64().unwrap();

    for (name, email) in [("Ana", "ana@example.com"), ("Bo", "=bo@example.com")] {
        let mut answers = good_answers();
        answers["your_name"]["first"] = json!(name);
        answers["email"] = json!(email);
        app.post("/api/v1/forms/contact-us/submissions")
            .json(json!({ "fields": answers }))
            .await;
    }

    let listed = app
        .get(format!("/api/v1/admin/forms/{form_id}/entries"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.1.answers.1.display", "ana@example.com")
        .assert_json_path("data.1.answers.2.display", "Sales")
        .assert_json_path("form.title", "Contact Us")
        .json();
    let ana = listed["data"][1]["id"].as_u64().unwrap();

    app.get(format!("/api/v1/admin/forms/{form_id}"))
        .token(&token)
        .await
        .assert_json_path("data.entries_count", 2)
        .assert_json_path("data.unread_count", 2);

    app.get(format!("/api/v1/admin/forms/{form_id}/entries?search=ANA@"))
        .token(&token)
        .await
        .assert_json_count_at("data", 1);
    app.get(format!("/api/v1/admin/forms/{form_id}/entries?search=nobody"))
        .token(&token)
        .await
        .assert_json_count_at("data", 0);

    app.get(format!("/api/v1/admin/form-entries/{ana}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("data.read", true);

    app.put(format!("/api/v1/admin/form-entries/{ana}"))
        .token(&token)
        .json(json!({ "starred": true }))
        .await
        .assert_ok()
        .assert_json_path("data.starred", true)
        .assert_json_path("data.read", true);

    app.get(format!("/api/v1/admin/forms/{form_id}/entries?starred=1"))
        .token(&token)
        .await
        .assert_json_count_at("data", 1);

    let csv = app
        .get(format!("/api/v1/admin/forms/{form_id}/entries/export"))
        .token(&token)
        .await
        .assert_ok()
        .text();
    assert!(csv.starts_with("\"Entry\",\"Submitted\",\"Your name\",\"Email\""));
    assert!(csv.contains("\"Ana Ruiz\""));
    assert!(csv.contains("\"'=bo@example.com\""));

    Ok(())
}

#[laravel::test]
async fn a_form_closes_once_it_reaches_its_limit(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;
    let mut form = contact_form();
    form["settings"]["limit_entries"] = json!(1);
    form["settings"]["closed_message"] = json!("Bookings are full.");
    create_form(&app, &token, form).await;

    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": good_answers() }))
        .await
        .assert_created();

    app.post("/api/v1/forms/contact-us/submissions")
        .json(json!({ "fields": good_answers() }))
        .await
        .assert_forbidden();

    app.get("/api/v1/forms/contact-us")
        .token(&key)
        .await
        .assert_json_path("data.open", false)
        .assert_json_path("data.closed_message", "Bookings are full.");

    Ok(())
}

#[laravel::test]
async fn pages_embed_forms_through_a_form_field(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let token = token_for(&admin).await?;
    let key = content_key_for(&admin).await?;
    let form = create_form(&app, &token, contact_form()).await;

    app.post("/api/v1/admin/field-groups")
        .token(&token)
        .json(json!({
            "title": "Page form",
            "location": [[{ "param": "post_type", "operator": "==", "value": "page" }]],
            "fields": [{ "label": "Form", "name": "form", "type": "form" }],
        }))
        .await
        .assert_created();

    app.post("/api/v1/admin/entries")
        .token(&token)
        .json(json!({
            "post_type": "page",
            "title": "Contact",
            "status": "published",
            "fields": { "form": form["id"] },
        }))
        .await
        .assert_created();

    app.get("/api/v1/entries/page/contact")
        .token(&key)
        .await
        .assert_ok()
        .assert_json_path("data.fields.form.slug", "contact-us")
        .assert_json_path("data.fields.form.submit_label", "Send")
        .assert_json_count_at("data.fields.form.fields", 6)
        .assert_json_missing_path("data.fields.form.settings");

    Ok(())
}

#[laravel::test]
async fn editors_manage_forms_and_authors_only_pick_them(app: Application) -> laravel::Result<()> {
    let admin = User::factory().administrator().create().await?;
    let editor = User::factory().editor().create().await?;
    let author = User::factory().role("author").create().await?;
    let form = create_form(&app, &token_for(&admin).await?, contact_form()).await;
    let id = form["id"].as_u64().unwrap();

    let editor_token = token_for(&editor).await?;
    app.put(format!("/api/v1/admin/forms/{id}"))
        .token(&editor_token)
        .json(json!({ "title": "Get in touch" }))
        .await
        .assert_ok()
        .assert_json_path("data.title", "Get in touch")
        .assert_json_count_at("data.fields", 6);
    app.get(format!("/api/v1/admin/forms/{id}/entries"))
        .token(&editor_token)
        .await
        .assert_ok();

    let author_token = token_for(&author).await?;
    app.get("/api/v1/admin/forms")
        .token(&author_token)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);
    app.get(format!("/api/v1/admin/forms/{id}/entries"))
        .token(&author_token)
        .await
        .assert_forbidden();
    app.delete(format!("/api/v1/admin/forms/{id}"))
        .token(&author_token)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn templates_create_forms_from_their_json(_app: Application) -> laravel::Result<()> {
    let form = app::cms::forms::create(&json!({
        "title": "Request a callback",
        "slug": "callback",
        "fields": [
            { "type": "text", "label": "Full name", "required": true },
            { "type": "file", "label": "Photos", "multiple": true, "max_files": 5, "allowed_extensions": ["jpg", "png"] },
        ],
        "settings": { "notifications": [{ "to": "info@example.com" }] },
    }))
    .await?;

    assert_eq!(form.slug, "callback");
    assert_eq!(form.fields[0].name, "full_name");
    assert_eq!(form.settings.notifications[0].to, "info@example.com");
    assert_eq!(form.settings.confirmations.len(), 1);

    assert!(
        app::cms::forms::create(&json!({ "title": "Again", "slug": "callback" }))
            .await
            .is_err()
    );

    Ok(())
}
