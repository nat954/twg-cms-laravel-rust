use laravel::http::Download;

use crate::cms::forms::notifications::display;
use crate::models::{Form, FormEntry, FormEntryStatus};

/// Every active entry of a form as a CSV file, one column per field.
pub async fn show(form: Form) -> laravel::Result<Download> {
    let fields: Vec<_> = form.fields.iter().filter(|field| field.kind.holds_value()).collect();
    let entries = FormEntry::query()
        .filter(FormEntry::form_id.eq(form.id))
        .filter(FormEntry::status.eq(FormEntryStatus::Active))
        .order_by(FormEntry::id)
        .get()
        .await?;

    let mut header = vec!["Entry".to_owned(), "Submitted".to_owned()];
    header.extend(fields.iter().map(|field| field.label().to_owned()));
    let mut csv = row(&header);

    for entry in &entries {
        let mut cells = vec![entry.id.to_string(), entry.created_at.to_string()];
        cells.extend(fields.iter().map(|field| display(field, entry.values.get(&field.name))));
        csv.push_str(&row(&cells));
    }

    Ok(Download::new(format!("{}-entries.csv", form.slug), csv))
}

fn row(cells: &[String]) -> String {
    let quoted: Vec<String> = cells
        .iter()
        .map(|cell| {
            // A leading formula character would run as a formula in a spreadsheet...
            let cell = if cell.starts_with(['=', '+', '-', '@']) {
                format!("'{cell}")
            } else {
                cell.clone()
            };
            format!("\"{}\"", cell.replace('"', "\"\""))
        })
        .collect();

    format!("{}\r\n", quoted.join(","))
}
