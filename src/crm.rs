pub mod directory;
pub mod links;
#[cfg(test)]
mod tests;

pub(crate) use directory::{export_contacts, import_contacts, ContactRecord};

fn database_error(failure: sqlx::Error) -> String {
    format!("Could not read or update CRM: {failure}")
}

pub(crate) fn clean_label(value: &str, label: &str, limit: usize) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > limit || value.chars().any(char::is_control) {
        return Err(format!("Enter a {label} between 1 and {limit} characters."));
    }
    Ok(value.into())
}

fn optional_text(value: Option<&str>, label: &str, limit: usize) -> Result<Option<String>, String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| clean_label(value, label, limit))
        .transpose()
}
