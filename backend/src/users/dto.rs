use serde::Serialize;

use crate::users::model::User;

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
