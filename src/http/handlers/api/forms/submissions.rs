use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use super::{Submission, find, rejected};
use crate::cms::forms::notifications::Submission as Sent;
use crate::cms::forms::{self, spam, submissions};
use crate::models::{FormEntry, FormEntryStatus};

/// Takes a visitor's submission: checks it, keeps it as an entry, sends the
/// form's notifications, and answers with the confirmation to show.
pub async fn store(
    Params(form): Params<String>,
    submission: ValidRequest<Submission>,
) -> laravel::Result<(StatusCode, Json<Value>)> {
    let form = find(&form).await?;
    let settings = &form.settings;

    if let Some(limit) = settings.limit_entries
        && forms::entries_of(&form).await? >= u64::from(limit)
    {
        return Err(laravel::abort_with(403, settings.closed_message.clone()));
    }

    let mut checked = submissions::check(&form.fields, &submission.fields, &submission.files, None);
    rejected(std::mem::take(&mut checked.errors))?;

    let suspicion = spam::suspicion(
        form.id,
        settings,
        submission.website_url.as_deref(),
        submission.token.as_deref(),
    );
    let status = if suspicion.is_some() {
        FormEntryStatus::Spam
    } else {
        FormEntryStatus::Active
    };

    let mut values = checked.values;
    let request = submission.request();
    let source_url = submission
        .source_url
        .clone()
        .or_else(|| request.header("referer").map(str::to_owned));

    let entry = if settings.store_entries {
        submissions::keep_files(form.id, &form.fields, &submission.files, &mut values).await?;

        Some(
            create!(FormEntry {
                form_id: form.id,
                values: Value::Object(values.clone()),
                status,
                ip: settings.save_ip.then(|| request.ip().to_string()),
                user_agent: settings
                    .save_ip
                    .then(|| request.header("user-agent").map(str::to_owned))
                    .flatten(),
                source_url: source_url.clone(),
            })
            .await?,
        )
    } else {
        None
    };

    let sent = Sent {
        form: &form,
        values: &values,
        entry: entry.as_ref(),
        source_url: source_url.as_deref(),
    };

    // A bot is told it succeeded, so it learns nothing, but nobody is emailed...
    if suspicion.is_none() {
        sent.notify()?;
    }

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "data": {
                "entry_id": entry.as_ref().filter(|_| suspicion.is_none()).map(|entry| entry.id),
                "confirmation": sent.confirmation(),
            },
        })),
    ))
}
