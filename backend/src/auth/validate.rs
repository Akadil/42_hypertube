use std::collections::HashSet;

use validator::Validate;

use crate::error::FieldError;

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const NAME_MAX: usize = 64;
pub const PASSWORD_MIN: usize = 8;
pub const PASSWORD_MAX: usize = 128;
pub const MAX_URL_LEN: usize = 2048;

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

/// Display names (first/last name) must be non-blank, within NAME_MAX,
/// free of control characters and free of HTML angle brackets.
pub fn valid_display_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= NAME_MAX
        && no_control_chars(name)
        && !name.contains(['<', '>'])
}

/// Preferred language is an ISO 639-1 code, e.g. "en".
pub fn valid_language(language: &str) -> bool {
    language.len() == 2 && language.chars().all(|c| c.is_ascii_lowercase())
}

/// Profile picture URLs must be http/https URLs or a local `/pictures/{owner_id}-...`
/// path owned by the requester.
pub fn valid_picture_url(value: &str, owner_id: i64) -> bool {
    if value.is_empty() || value.len() > MAX_URL_LEN || !no_control_chars(value) {
        return false;
    }
    if let Some(filename) = value.strip_prefix("/pictures/") {
        let prefix = format!("{owner_id}-");
        return filename.starts_with(&prefix)
            && !filename.contains('/')
            && !filename.contains('\\')
            && !filename.contains("..")
            && filename
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    }
    match reqwest::Url::parse(value) {
        Ok(url) => matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        Err(_) => false,
    }
}

/// Strips all HTML tags (including `<script>` and `<style>` bodies), leaving
/// plain text safe against HTML and script injection.
pub fn sanitize_plain_text(input: &str) -> String {
    ammonia::Builder::default()
        .tags(HashSet::new())
        .clean(input)
        .to_string()
}

/// Password policy: 8 to 128 characters with lower case, upper case and a
/// digit. Keeps accounts safe without imposing a specific scheme.
pub fn password_problems(password: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let len = password.chars().count();
    if !(PASSWORD_MIN..=PASSWORD_MAX).contains(&len) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_strips_all_html_and_scripts() {
        assert_eq!(sanitize_plain_text("Great movie!"), "Great movie!");
        assert_eq!(sanitize_plain_text("<script>alert(1)</script>hi"), "hi");
        assert_eq!(
            sanitize_plain_text("<img src=x onerror=alert(1)><b>bold</b>"),
            "bold"
        );
        assert_eq!(sanitize_plain_text("<script>alert(1)</script>"), "");
    }

    #[test]
    fn validates_picture_urls() {
        assert!(valid_picture_url("https://example.com/pic.png", 7));
        assert!(valid_picture_url("http://example.com/a/b.jpg", 7));
        assert!(valid_picture_url("/pictures/7-abc123.png", 7));
        assert!(!valid_picture_url("/pictures/8-abc123.png", 7));
        assert!(!valid_picture_url("/pictures/7-../other.png", 7));
        assert!(!valid_picture_url("javascript:alert(1)", 7));
        assert!(!valid_picture_url("data:text/html,<script>", 7));
        assert!(!valid_picture_url("https://example.com/a\0b", 7));
    }
}
