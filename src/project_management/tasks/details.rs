use super::Details;

pub(super) fn validate_label(value: &str, label: &str, max: usize) -> Result<(), String> {
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(format!(
            "{label} must have 1 to {max} characters and contain no control characters."
        ));
    }
    Ok(())
}

pub(super) fn is_calendar_date(value: &str) -> bool {
    let [a, b, c, d, b'-', e, f, b'-', g, h] = *value.as_bytes() else {
        return false;
    };
    let digits = [a, b, c, d, e, f, g, h];
    if !digits.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let year = value[..4].parse::<u16>().unwrap();
    let month = value[5..7].parse::<u8>().unwrap();
    let day = value[8..].parse::<u8>().unwrap();
    let leap_year =
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return false,
    };
    year > 0 && (1..=max_day).contains(&day)
}

pub(super) fn validate_description(description: &str) -> Result<(), String> {
    if description.chars().count() > 20000
        || description
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\t' | '\n' | '\r'))
    {
        return Err("Enter a description of up to 20,000 characters.".into());
    }
    Ok(())
}

impl Details {
    pub(super) fn validate(&self) -> Result<(), String> {
        validate_label(self.title.trim(), "Task title", 200)?;
        validate_description(&self.description)?;
        if [&self.start_date, &self.due_date]
            .into_iter()
            .flatten()
            .any(|date| !is_calendar_date(date))
        {
            return Err("Choose valid calendar dates.".into());
        }
        if let (Some(start), Some(due)) = (&self.start_date, &self.due_date) {
            if start > due {
                return Err("The due date must be on or after the start date.".into());
            }
        }
        Ok(())
    }
}
