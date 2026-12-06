use validator::Validate;

use crate::error::FieldError;

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const NAME_MAX: usize = 64;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 128;

/// Text fields must not contain control characters: Postgres rejects them
/// and they have no legitimate use in names, emails or comments.
pub fn no_control_chars(value: &str) -> bool {
    !value.chars().any(|c| c.is_control())
}

/// Usernames are used in URLs and HTML, so only a safe character set.
pub fn valid_username(username: &str) -> bool {
    (USERNAME_MIN..=USERNAME_MAX).contains(&username.len())
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// Preferred language is an ISO 639-1 code, e.g. "en".
pub fn valid_language(language: &str) -> bool {
    language.len() == 2 && language.chars().all(|c| c.is_ascii_lowercase())
}

/// Password policy: 8 to 128 characters with lower case, upper case and a
/// digit. Keeps accounts safe without imposing a specific scheme.
pub fn password_problems(password: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if password.len() < PASSWORD_MIN || password.len() > PASSWORD_MAX {
        problems.push(format!(
            "password must be {PASSWORD_MIN} to {PASSWORD_MAX} characters"
        ));
    }
    if !password.chars().any(|c| c.is_ascii_lowercase()) {
        problems.push("password needs a lowercase letter".to_string());
    }
    if !password.chars().any(|c| c.is_ascii_uppercase()) {
        problems.push("password needs an uppercase letter".to_string());
    }
    if !password.chars().any(|c| c.is_ascii_digit()) {
        problems.push("password needs a digit".to_string());
    }
    problems
}

/// Turns validator's error tree into our field error list.
pub fn field_errors<T: Validate>(value: &T) -> Result<(), Vec<FieldError>> {
    match value.validate() {
        Ok(()) => Ok(()),
        Err(errors) => {
            let mut out = Vec::new();
            for (field, errs) in errors.field_errors() {
                for err in errs {
                    out.push(FieldError {
                        field: field.to_string(),
                        message: err
                            .message
                            .clone()
                            .map(|m| m.into_owned())
                            .unwrap_or_else(|| format!("invalid {field}")),
                    });
                }
            }
            Err(out)
        }
    }
}
