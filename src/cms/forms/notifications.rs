//! What follows a submission: the emails a form sends and the confirmation the
//! visitor sees. Both may quote the submission through merge tags such as
//! `{email}`, `{all_fields}` or `{form_title}`.

use laravel::mail::{self, Address, Mailable, Message};
use serde_json::{Map, Value, json};

use super::{Confirmation, ConfirmationKind, FormField, FormFieldType};
use crate::cms::fields::is_email;
use crate::models::{Form, FormEntry};

/// A submission, as merge tags see it.
pub struct Submission<'a> {
    pub form: &'a Form,
    pub values: &'a Map<String, Value>,
    pub entry: Option<&'a FormEntry>,
    pub source_url: Option<&'a str>,
}

#[derive(Clone, Copy, PartialEq)]
enum Medium {
    Text,
    Html,
}

impl Submission<'_> {
    fn merge(&self, template: &str, medium: Medium) -> String {
        let mut output = String::new();
        let mut rest = template;

        while let Some(start) = rest.find('{') {
            output.push_str(&rest[..start]);
            let after = &rest[start + 1..];

            match after.find('}') {
                Some(end) if after[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
                    let tag = &after[..end];
                    match self.tag(tag, medium) {
                        Some(value) => output.push_str(&value),
                        None => output.push_str(&rest[start..start + end + 2]),
                    }
                    rest = &after[end + 1..];
                }
                _ => {
                    output.push('{');
                    rest = after;
                }
            }
        }

        output.push_str(rest);
        output
    }

    fn tag(&self, tag: &str, medium: Medium) -> Option<String> {
        let shown = |text: String| match medium {
            Medium::Html => escape(&text),
            _ => text,
        };

        let value = match tag {
            "all_fields" => {
                return Some(match medium {
                    Medium::Html => self.all_fields_html(),
                    _ => self.all_fields_text(),
                });
            }
            "form_title" => self.form.title.clone(),
            "entry_id" => self.entry.map(|entry| entry.id.to_string()).unwrap_or_default(),
            "entry_url" => self
                .entry
                .map(|entry| laravel::url::to(&format!("/admin/forms/{}/entries/{}", self.form.id, entry.id)))
                .unwrap_or_default(),
            "source_url" => self.source_url.unwrap_or_default().to_owned(),
            "date" => laravel::now().strftime("%Y-%m-%d %H:%M").to_string(),
            name => {
                let field = self.form.fields.iter().find(|field| field.name == name)?;
                display(field, self.values.get(name))
            }
        };

        Some(shown(value))
    }

    fn answered(&self) -> impl Iterator<Item = (&FormField, String)> {
        self.form
            .fields
            .iter()
            .filter(|field| field.kind.holds_value() && field.kind != FormFieldType::Hidden)
            .filter_map(|field| {
                let shown = display(field, self.values.get(&field.name));
                (!shown.is_empty()).then_some((field, shown))
            })
    }

    fn all_fields_text(&self) -> String {
        self.answered()
            .map(|(field, shown)| format!("{}: {shown}", field.label()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn all_fields_html(&self) -> String {
        let rows: String = self
            .answered()
            .map(|(field, shown)| {
                format!(
                    "<tr><th align=\"left\" valign=\"top\" style=\"padding:6px 12px 6px 0;color:#52525b\">{}</th><td style=\"padding:6px 0\">{}</td></tr>",
                    escape(field.label()),
                    escape(&shown).replace('\n', "<br>")
                )
            })
            .collect();

        format!("<table cellpadding=\"0\" cellspacing=\"0\" style=\"border-collapse:collapse\">{rows}</table>")
    }

    /// The confirmation to show: the first conditional one that matches, else the first without conditions.
    pub fn confirmation(&self) -> Value {
        let confirmations = &self.form.settings.confirmations;
        let chosen = confirmations
            .iter()
            .find(|confirmation| {
                confirmation
                    .conditions
                    .as_ref()
                    .is_some_and(|logic| !logic.rules.is_empty() && logic.allows(self.values))
            })
            .or_else(|| {
                confirmations.iter().find(|confirmation| {
                    confirmation
                        .conditions
                        .as_ref()
                        .is_none_or(|logic| logic.rules.is_empty())
                })
            });
        let fallback = Confirmation::default();
        let chosen = chosen.unwrap_or(&fallback);

        match chosen.kind {
            ConfirmationKind::Message => json!({
                "type": "message",
                "message": self.merge(&chosen.message, Medium::Text),
                "html": paragraphs(&self.merge(&chosen.message, Medium::Html)),
            }),
            ConfirmationKind::Redirect => json!({
                "type": "redirect",
                "url": self.merge_url(&chosen.url),
            }),
        }
    }

    fn merge_url(&self, url: &str) -> String {
        let Some((base, query)) = url.split_once('?') else {
            return url.to_owned();
        };

        let merged: Vec<String> = query
            .split('&')
            .map(|pair| match pair.split_once('=') {
                Some((key, value)) => format!("{key}={}", encoded(&self.merge(value, Medium::Text))),
                None => pair.to_owned(),
            })
            .collect();

        format!("{base}?{}", merged.join("&"))
    }

    /// Sends each active notification whose conditions match.
    pub fn notify(&self) -> laravel::Result<usize> {
        let mut sent = 0;

        for notification in &self.form.settings.notifications {
            if !notification.active
                || !notification
                    .conditions
                    .as_ref()
                    .is_none_or(|logic| logic.allows(self.values))
            {
                continue;
            }

            let to = self.addresses(&notification.to);
            if to.is_empty() {
                continue;
            }

            let mut message = Message::new()
                .subject(self.merge(&notification.subject, Medium::Text))
                .html(paragraphs(&self.merge(&notification.message, Medium::Html)))
                .text(self.merge(&notification.message, Medium::Text))
                .cc(self.addresses(&notification.cc))
                .bcc(self.addresses(&notification.bcc));

            if let Some(reply_to) = self.addresses(&notification.reply_to).into_iter().next() {
                message = message.reply_to(reply_to);
            }
            if !notification.from_name.trim().is_empty() {
                let config = laravel::config();
                let from = config.mail.from.email().to_owned();
                message =
                    message.from(Address::new(&from).with_name(self.merge(&notification.from_name, Medium::Text)));
            }

            mail::to(to).send_background(FormNotification { message })?;
            sent += 1;
        }

        Ok(sent)
    }

    fn addresses(&self, list: &str) -> Vec<String> {
        self.merge(list, Medium::Text)
            .split([',', ';'])
            .map(str::trim)
            .filter(|address| is_email(address))
            .map(str::to_owned)
            .collect()
    }
}

/// An email a form sends when it is submitted.
pub struct FormNotification {
    pub message: Message,
}

impl Mailable for FormNotification {
    fn build(&self) -> laravel::Result<Message> {
        Ok(self.message.clone())
    }
}

/// A stored value as a person reads it: choice labels, joined parts, file names.
pub fn display(field: &FormField, value: Option<&Value>) -> String {
    let label_of = |value: &str| {
        field
            .choices
            .iter()
            .find(|choice| choice.value == value)
            .map_or_else(|| value.to_owned(), |choice| choice.label.clone())
    };

    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(true)) => "Yes".to_owned(),
        Some(Value::Bool(false)) => "No".to_owned(),
        Some(Value::String(text)) => label_of(text),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::String(text) => label_of(text),
                Value::Object(file) => file.get("name").and_then(Value::as_str).unwrap_or_default().to_owned(),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join(", "),
        Some(Value::Object(parts)) => {
            let ordered: Vec<&str> = field
                .kind
                .parts()
                .iter()
                .filter_map(|(name, _, _)| parts.get(*name).and_then(Value::as_str))
                .collect();

            match field.kind {
                FormFieldType::Address => ordered.join("\n"),
                _ => ordered.join(" "),
            }
        }
    }
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Plain text, already escaped, as HTML paragraphs.
fn paragraphs(text: &str) -> String {
    text.split("\n\n")
        .filter(|paragraph| !paragraph.trim().is_empty())
        .map(|paragraph| {
            if paragraph.trim_start().starts_with("<table") {
                paragraph.to_owned()
            } else {
                format!("<p>{}</p>", paragraph.trim().replace('\n', "<br>"))
            }
        })
        .collect()
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}
