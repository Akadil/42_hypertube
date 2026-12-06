use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::{error::ApiError, users::model::User};

/// List entry for GET /users, matching the `UserSummary` schema.
#[derive(Debug, Serialize)]
pub struct UserSummary {
    pub id: i64,
    pub username: String,
}

impl From<&User> for UserSummary {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            username: user.username.clone(),
        }
    }
}

/// Full profile, matching the `User` schema. `email` and `language` are
/// private: they are only serialized for the profile owner.
#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: i64,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    pub picture_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

impl UserResponse {
    /// Everything, for the owner (login/register/me/own profile).
    pub fn owner(user: &User) -> Self {
        Self {
            id: user.id,
            username: user.username.clone(),
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
            picture_url: user.profile_picture_url.clone(),
            email: Some(user.email.clone()),
            language: Some(user.language.clone()),
        }
    }

    /// Public view: email and language stay private.
    pub fn public(user: &User) -> Self {
        Self {
            email: None,
            language: None,
            ..Self::owner(user)
        }
    }
}

/// Response body of PUT /users/{id}/picture.
#[derive(Debug, Serialize)]
pub struct PictureResponse {
    pub picture_url: String,
}

/// PATCH /users/{id} body. Every field is optional, at least one required.
#[derive(Deserialize, Validate)]
pub struct UserUpdate {
    pub username: Option<String>,
    #[validate(email)]
    pub email: Option<String>,
    pub password: Option<String>,
    pub picture_url: Option<String>,
    #[validate(length(min = 1, max = 64))]
    pub first_name: Option<String>,
    #[validate(length(min = 1, max = 64))]
    pub last_name: Option<String>,
    pub language: Option<String>,
}

impl UserUpdate {
    pub fn has_any_field(&self) -> bool {
        self.username.is_some()
            || self.email.is_some()
            || self.password.is_some()
            || self.picture_url.is_some()
            || self.first_name.is_some()
            || self.last_name.is_some()
            || self.language.is_some()
    }
}

/// Pagination query shared by list endpoints. 1-based pages.
#[derive(Debug, Deserialize)]
pub struct PageQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
}

fn default_page() -> u32 {
    1
}

fn default_limit() -> u32 {
    20
}

pub const MAX_PAGE_LIMIT: u32 = 100;

impl PageQuery {
    pub fn validate(&self) -> Result<(), ApiError> {
        if self.page == 0 {
            return Err(ApiError::BadRequest("page must be at least 1".to_string()));
        }
        if self.limit == 0 || self.limit > MAX_PAGE_LIMIT {
            return Err(ApiError::BadRequest(format!(
                "limit must be between 1 and {MAX_PAGE_LIMIT}"
            )));
        }
        Ok(())
    }

    pub fn offset(&self) -> i64 {
        (self.page.max(1) - 1) as i64 * self.limit as i64
    }
}
