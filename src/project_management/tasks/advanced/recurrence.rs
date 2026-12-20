use super::super::ordering;
use super::{activity, database_error};
use crate::integrations::automation::{self, Trigger};
use chrono::{Datelike, Days, Months, NaiveDate};
use sqlx::SqliteConnection;

#[derive(sqlx::FromRow)]
struct RecurringTask {
    recurrence: String,
    recurrence_anchor_day: Option<u32>,
    start_date: Option<String>,
    due_date: String,
}

fn next_due(date: NaiveDate, recurrence: &str, anchor: Option<u32>) -> Option<NaiveDate> {
    match recurrence {
        "daily" => date.checked_add_days(Days::new(1)),
        "weekly" => date.checked_add_days(Days::new(7)),
        "monthly" => {
            let first = date.with_day(1)?.checked_add_months(Months::new(1))?;
            let last = first.checked_add_months(Months::new(1))?.pred_opt()?;
            first.with_day(anchor?.min(last.day()))
        }
        _ => None,
    }
    .filter(|next| next.year() <= 9999)
}

pub(super) async fn schedule(
    connection: &mut SqliteConnection,
    task_id: i64,
    estimate_minutes: Option<i64>,
    recurrence: Option<String>,
) -> Result<(), String> {
    if estimate_minutes.is_some_and(|minutes| !(1..=525_600).contains(&minutes)) {
        return Err("Enter an estimate between 1 and 525,600 minutes.".into());
    }
    if recurrence
        .as_deref()
        .is_some_and(|rule| !matches!(rule, "daily" | "weekly" | "monthly"))
    {
        return Err("Choose a valid repeat schedule.".into());
    }
    if recurrence.is_some() {
        let (is_root, due): (bool, Option<String>) = sqlx::query_as(
            "SELECT parent_task_id IS NULL, due_date FROM project_tasks WHERE id = ?",
        )
        .bind(task_id)
        .fetch_one(&mut *connection)
        .await
        .map_err(database_error)?;
        if !is_root || due.is_none() {
            return Err("Repeats require a top-level task with a due date.".into());
        }
    }
    let result = sqlx::query(
        "UPDATE project_tasks SET estimate_minutes = ?1, recurrence = ?2,
            recurrence_anchor_day = CASE WHEN ?2 IS 'monthly'
                THEN COALESCE(recurrence_anchor_day, CAST(strftime('%d', due_date) AS INTEGER)) END
         WHERE id = ?3 AND (estimate_minutes IS NOT ?1 OR recurrence IS NOT ?2)",
    )
    .bind(estimate_minutes)
    .bind(recurrence)
    .bind(task_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    if result.rows_affected() > 0 {
        activity::record(
            connection,
            task_id,
            "Estimate or repeat schedule updated",
            None,
        )
        .await?;
    }
    Ok(())
}

pub(crate) async fn after_completion(
    connection: &mut SqliteConnection,
    list_id: i64,
    task_id: i64,
) -> Result<(), String> {
    let Some(rule): Option<RecurringTask> = sqlx::query_as(
        "SELECT original.recurrence, original.recurrence_anchor_day, original.start_date, original.due_date
         FROM project_tasks AS original JOIN active_project_items AS list ON list.id = original.list_id
         WHERE original.id = ? AND original.list_id = ? AND original.recurrence IS NOT NULL
           AND original.archived_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM project_tasks WHERE recurrence_source_id = original.id)",
    )
    .bind(task_id)
    .bind(list_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?
    else {
        return Ok(());
    };
    let due = rule
        .due_date
        .parse::<NaiveDate>()
        .map_err(database_error_for_date)?;
    let next = next_due(due, &rule.recurrence, rule.recurrence_anchor_day)
        .ok_or("The next occurrence is beyond the supported calendar range.")?;
    let start = rule
        .start_date
        .as_deref()
        .map(|start| {
            let start = start
                .parse::<NaiveDate>()
                .map_err(database_error_for_date)?;
            start.checked_add_signed(next - due).ok_or_else(|| {
                "The next start date is outside the supported calendar range.".to_string()
            })
        })
        .transpose()?;
    let status_id: i64 = sqlx::query_scalar(
        "SELECT id FROM project_statuses WHERE list_id = ? AND category IN ('open', 'active')
         ORDER BY category = 'open' DESC, position LIMIT 1",
    )
    .bind(list_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(database_error)?
    .ok_or("Add an open or active status for the next occurrence.")?;
    let position = ordering::next_position(connection, list_id, status_id).await?;
    let next = next.to_string();
    let new_id: i64 = sqlx::query_scalar(
        "INSERT INTO project_tasks (
           list_id, status_id, title, description, priority, start_date, due_date, position,
           estimate_minutes, recurrence, recurrence_anchor_day, recurrence_source_id
         )
         SELECT list_id, ?, title, description, priority, ?, ?, ?, estimate_minutes,
           recurrence, recurrence_anchor_day, id FROM project_tasks WHERE id = ?
         RETURNING id",
    )
    .bind(status_id)
    .bind(start.map(|date| date.to_string()))
    .bind(&next)
    .bind(position)
    .bind(task_id)
    .fetch_one(&mut *connection)
    .await
    .map_err(database_error)?;
    sqlx::query(
        "INSERT INTO calendar_task_settings(task_id,sync_mode)
        SELECT ?,sync_mode FROM calendar_task_settings WHERE task_id=?",
    )
    .bind(new_id)
    .bind(task_id)
    .execute(&mut *connection)
    .await
    .map_err(database_error)?;
    for statement in [
        "INSERT INTO project_task_tags (task_id, tag_id) SELECT ?, tag_id FROM project_task_tags WHERE task_id = ?",
        "INSERT INTO project_checklist_items (task_id, title) SELECT ?, title FROM project_checklist_items WHERE task_id = ? ORDER BY id",
        "INSERT INTO project_custom_field_values (task_id, field_id, list_id, value)
         SELECT ?, field_id, list_id, value FROM project_custom_field_values WHERE task_id = ?",
        "INSERT INTO project_task_reminders (task_id, days_before, local_minute)
         SELECT ?, days_before, local_minute FROM project_task_reminders WHERE task_id = ?",
        "INSERT INTO crm_task_contacts (task_id, contact_id)
         SELECT ?, contact_id FROM crm_task_contacts WHERE task_id = ?",
    ] {
        sqlx::query(statement).bind(new_id).bind(task_id).execute(&mut *connection).await.map_err(database_error)?;
    }
    activity::record(connection, task_id, "Next occurrence created", Some(&next)).await?;
    activity::record(connection, new_id, "Created from repeat schedule", None).await?;
    automation::run(connection, list_id, new_id, Trigger::Created, None).await
}

fn database_error_for_date(error: chrono::ParseError) -> String {
    format!("Could not read the recurring task's dates: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_schedule_clamps_without_losing_the_original_day() {
        let jan = NaiveDate::from_ymd_opt(2028, 1, 31).unwrap();
        let feb = next_due(jan, "monthly", Some(31)).unwrap();
        assert_eq!(feb.to_string(), "2028-02-29");
        assert_eq!(
            next_due(feb, "monthly", Some(31)).unwrap().to_string(),
            "2028-03-31"
        );
    }
}
