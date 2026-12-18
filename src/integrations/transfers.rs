use super::{database_error, files};
use crate::crm::{directory::ImportSummary, export_contacts, import_contacts, ContactRecord};
use chrono::{Days, NaiveDate, Utc};
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, State};

const MAX_CSV_BYTES: usize = 5 * 1024 * 1024;
const MAX_CONTACTS: usize = 5_000;

#[derive(sqlx::FromRow)]
struct CalendarTask {
    id: i64,
    title: String,
    start_date: Option<String>,
    due_date: Option<String>,
    created_at: String,
}

#[derive(Serialize)]
pub struct ExportSummary {
    records: usize,
}

fn contacts_from_csv(bytes: &[u8]) -> Result<Vec<ContactRecord>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes));
    let headers = reader
        .headers()
        .map_err(|failure| format!("Could not read CSV headers: {failure}"))?;
    if !headers.iter().any(|field| field == "name") {
        return Err(
            "CSV files need a name column. Optional columns are email, phone, and company.".into(),
        );
    }
    let mut rows = Vec::new();
    for (index, record) in reader.deserialize().enumerate() {
        if index == MAX_CONTACTS {
            return Err("Import up to 5,000 contacts per CSV file.".into());
        }
        let mut contact: ContactRecord =
            record.map_err(|failure| format!("Could not read CSV row {}: {failure}", index + 2))?;
        contact.name = imported_cell(contact.name);
        contact.email = contact.email.map(imported_cell);
        contact.phone = contact.phone.map(imported_cell);
        contact.company = contact.company.map(imported_cell);
        rows.push(contact);
    }
    if rows.is_empty() {
        return Err("The CSV file does not contain any contacts.".into());
    }
    Ok(rows)
}

fn spreadsheet_cell(value: &str) -> String {
    if value.starts_with('\'') || value.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{value}")
    } else {
        value.into()
    }
}

fn imported_cell(value: String) -> String {
    if let Some(unquoted) = value.strip_prefix('\'') {
        if unquoted.starts_with('\'') || unquoted.trim_start().starts_with(['=', '+', '-', '@']) {
            return unquoted.into();
        }
    }
    value
}

fn contacts_csv(records: &[ContactRecord]) -> Result<Vec<u8>, String> {
    let mut output = csv::Writer::from_writer(Vec::new());
    output
        .write_record(["name", "email", "phone", "company"])
        .map_err(|failure| format!("Could not write CSV: {failure}"))?;
    for contact in records {
        output
            .write_record([
                spreadsheet_cell(&contact.name),
                spreadsheet_cell(contact.email.as_deref().unwrap_or("")),
                spreadsheet_cell(contact.phone.as_deref().unwrap_or("")),
                spreadsheet_cell(contact.company.as_deref().unwrap_or("")),
            ])
            .map_err(|failure| format!("Could not write CSV: {failure}"))?;
    }
    output
        .into_inner()
        .map_err(|failure| format!("Could not finish CSV: {failure}"))
}

fn escape_ics(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\\n")
        .replace(';', "\\;")
        .replace(',', "\\,")
}

fn calendar_line(output: &mut String, line: &str) {
    let mut bytes = 0;
    for ch in line.chars() {
        if bytes + ch.len_utf8() > 75 {
            output.push_str("\r\n ");
            bytes = 1;
        }
        output.push(ch);
        bytes += ch.len_utf8();
    }
    output.push_str("\r\n");
}

fn calendar_ics(tasks: Vec<CalendarTask>) -> Result<Vec<u8>, String> {
    let mut output = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Launchpad//Project Calendar//EN\r\nCALSCALE:GREGORIAN\r\n");
    for task in tasks {
        let start = task
            .start_date
            .as_deref()
            .or(task.due_date.as_deref())
            .ok_or("This task has no calendar date.")?;
        let end = task
            .due_date
            .as_deref()
            .unwrap_or(start)
            .parse::<NaiveDate>()
            .map_err(|failure| format!("Could not export the task date: {failure}"))?;
        let stamp = chrono::DateTime::parse_from_rfc3339(&task.created_at)
            .map_err(|failure| format!("Could not read the task creation time: {failure}"))?;
        let uid = format!(
            "UID:task-{}-{}@local.allinone",
            task.id,
            stamp.timestamp_millis()
        );
        calendar_line(&mut output, "BEGIN:VEVENT");
        calendar_line(&mut output, &uid);
        calendar_line(
            &mut output,
            &format!(
                "DTSTAMP:{}",
                stamp.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ")
            ),
        );
        calendar_line(
            &mut output,
            &format!("DTSTART;VALUE=DATE:{}", start.replace('-', "")),
        );
        if let Some(exclusive_end) = end
            .checked_add_days(Days::new(1))
            .filter(|date| date.to_string().len() == 10)
        {
            calendar_line(
                &mut output,
                &format!("DTEND;VALUE=DATE:{}", exclusive_end.format("%Y%m%d")),
            );
        }
        calendar_line(&mut output, &format!("SUMMARY:{}", escape_ics(&task.title)));
        calendar_line(&mut output, "TRANSP:TRANSPARENT");
        calendar_line(&mut output, "END:VEVENT");
    }
    calendar_line(&mut output, "END:VCALENDAR");
    Ok(output.into_bytes())
}

#[tauri::command]
pub async fn import_contacts_csv(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
) -> Result<Option<ImportSummary>, String> {
    let Some((_, contents)) =
        files::pick_and_read(app, "Import CRM contacts", Some("csv"), MAX_CSV_BYTES).await?
    else {
        return Ok(None);
    };
    let contacts = contacts_from_csv(&contents)?;
    import_contacts(&pool, contacts).await.map(Some)
}

#[tauri::command]
pub async fn export_contacts_csv(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
) -> Result<Option<ExportSummary>, String> {
    let contacts = export_contacts(&pool).await?;
    if contacts.is_empty() {
        return Err("There are no active contacts to export.".into());
    }
    let saved =
        files::pick_and_write(app, "launchpad-contacts.csv", contacts_csv(&contacts)?).await?;
    Ok(saved.then_some(ExportSummary {
        records: contacts.len(),
    }))
}

#[tauri::command]
pub async fn export_project_calendar(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
    list_id: Option<i64>,
) -> Result<Option<ExportSummary>, String> {
    let tasks: Vec<CalendarTask> = sqlx::query_as(
        "SELECT id, title, start_date, due_date, created_at FROM active_project_tasks
         WHERE (start_date IS NOT NULL OR due_date IS NOT NULL) AND (?1 IS NULL OR list_id = ?1)
         ORDER BY COALESCE(start_date, due_date), id",
    )
    .bind(list_id)
    .fetch_all(&*pool)
    .await
    .map_err(database_error)?;
    if tasks.is_empty() {
        return Err("There are no dated tasks to export for this selection.".into());
    }
    let records = tasks.len();
    let saved = files::pick_and_write(app, "launchpad-calendar.ics", calendar_ics(tasks)?).await?;
    Ok(saved.then_some(ExportSummary { records }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_folded_date_only_events_and_escapes_calendar_values() {
        let data = calendar_ics(vec![CalendarTask {
            id: 1,
            title: "Résumé; confirm, then\\send\n".repeat(8),
            start_date: Some("2028-02-29".into()),
            due_date: Some("2028-03-01".into()),
            created_at: "2028-01-01T12:30:45.000Z".into(),
        }])
        .unwrap();
        let text = String::from_utf8(data).unwrap();
        assert!(text.contains("PRODID:-//Launchpad//Project Calendar//EN\r\n"));
        assert!(text.contains("UID:task-1-1830342645000@local.allinone\r\n"));
        assert!(text.contains("DTSTART;VALUE=DATE:20280229\r\nDTEND;VALUE=DATE:20280302"));
        assert!(text.contains("SUMMARY:Résumé\\; confirm\\, then\\\\send\\n"));
        assert!(text.contains("\r\n "));
        assert!(text.split("\r\n").all(|line| line.len() <= 75));
    }

    #[test]
    fn reads_quoted_contacts_and_exports_spreadsheet_safe_values() {
        let data = b"name,email,phone,company\r\n\"Parker, Pat\",pat@example.org,+1234,Studio\r\n";
        let rows = contacts_from_csv(data).unwrap();
        assert_eq!(rows[0].name, "Parker, Pat");
        let output = String::from_utf8(contacts_csv(&rows).unwrap()).unwrap();
        assert!(output.contains("pat@example.org,'+1234,Studio"));
        assert_eq!(
            contacts_from_csv(output.as_bytes()).unwrap()[0]
                .phone
                .as_deref(),
            Some("+1234")
        );
        assert!(contacts_from_csv(b"username\nPat\n").is_err());
    }
}
