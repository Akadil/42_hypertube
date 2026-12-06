use axum::{extract::State, http::StatusCode, Json};

use crate::{
    auth::{
        extractor::{Auth, AuthUser, Subject},
        password, session, validate,
    },
    error::{ApiError, ApiResult, FieldError},
    extract::{ApiJson, ApiMultipart, ApiPath, ApiQuery},
    state::AppState,
    users::{
        dto::{PageQuery, PictureResponse, UserResponse, UserSummary, UserUpdate},
        picture, repo,
    },
};

/// GET /users: list of {id, username}. Any authenticated caller.
pub async fn list_users(
    State(state): State<AppState>,
    _auth: Auth,
    ApiQuery(query): ApiQuery<PageQuery>,
) -> ApiResult<Json<Vec<UserSummary>>> {
    query.validate()?;
    let users = repo::list(&state.pool, query.limit as i64, query.offset()).await?;
    Ok(Json(users.iter().map(UserSummary::from).collect()))
}

/// GET /users/me: the caller's own profile, with private fields.
pub async fn get_me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> ApiResult<Json<UserResponse>> {
    let user = repo::by_id(&state.pool, auth.id)
        .await?
        .ok_or_else(|| ApiError::NotFound("user not found".to_string()))?;
    Ok(Json(UserResponse::owner(&user)))
}

/// GET /users/{id}: public profile, plus email and language for the owner.
pub async fn get_user(
    State(state): State<AppState>,
    auth: Auth,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<Json<UserResponse>> {
    let user = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("user not found".to_string()))?;
    let is_owner = matches!(auth.subject, Subject::User(user_id) if user_id == id);
    let response = if is_owner {
        UserResponse::owner(&user)
    } else {
        UserResponse::public(&user)
    };
    Ok(Json(response))
}

/// PATCH /users/{id}: own profile only, otherwise 403.
pub async fn update_user(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(id): ApiPath<i64>,
    ApiJson(update): ApiJson<UserUpdate>,
) -> ApiResult<Json<UserResponse>> {
    if auth.id != id {
        return Err(ApiError::Forbidden);
    }
    if !update.has_any_field() {
        return Err(ApiError::BadRequest(
            "at least one field must be provided".to_string(),
        ));
    }
    validate_update(&update, id)?;

    let mut user = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("user not found".to_string()))?;

    if let Some(username) = update.username {
        user.username = username;
    }
    if let Some(email) = update.email {
        user.email = email.trim().to_ascii_lowercase();
    }
    if let Some(first_name) = update.first_name {
        user.first_name = first_name.trim().to_string();
    }
    if let Some(last_name) = update.last_name {
        user.last_name = last_name.trim().to_string();
    }
    if let Some(language) = update.language {
        user.language = language;
    }
    if let Some(picture_url) = update.picture_url {
        user.profile_picture_url = Some(picture_url);
    }
    let password_changed = if let Some(password) = update.password {
        user.password_hash = Some(password::hash_password_async(password).await?);
        true
    } else {
        false
    };

    // Update the row and revoke other sessions atomically so a failed update
    // (for example, a 409 conflict on username) does not drop active sessions.
    let mut tx = state.pool.begin().await?;
    let updated = repo::update(&mut *tx, &user)
        .await
        .map_err(|err| {
            if repo::is_unique_violation(&err) {
                ApiError::Conflict("email or username already taken".to_string())
            } else {
                ApiError::from(err)
            }
        })?
        .ok_or_else(|| ApiError::NotFound("user not found".to_string()))?;
    if password_changed {
        session::revoke_all_for_user_except(&mut *tx, updated.id, auth.jti).await?;
    }
    tx.commit().await?;
    Ok(Json(UserResponse::owner(&updated)))
}

fn validate_update(update: &UserUpdate, owner_id: i64) -> Result<(), ApiError> {
    let mut errors = validate::field_errors(update).err().unwrap_or_default();
    for (field, value) in [
        ("username", &update.username),
        ("email", &update.email),
        ("password", &update.password),
        ("first_name", &update.first_name),
        ("last_name", &update.last_name),
    ] {
        if let Some(value) = value {
            if !validate::no_control_chars(value) {
                errors.push(FieldError {
                    field: field.to_string(),
                    message: "must not contain control characters".to_string(),
                });
            }
        }
    }
    for (field, value) in [
        ("first_name", &update.first_name),
        ("last_name", &update.last_name),
    ] {
        if let Some(value) = value {
            if validate::no_control_chars(value) && !validate::valid_display_name(value) {
                errors.push(FieldError {
                    field: field.to_string(),
                    message: format!(
                        "{field} must be non-blank, at most {} characters and contain no HTML tags",
                        validate::NAME_MAX
                    ),
                });
            }
        }
    }
    if let Some(username) = &update.username {
        if !validate::valid_username(username) {
            errors.push(FieldError {
                field: "username".to_string(),
                message: format!(
                    "username must be {} to {} characters of letters, digits, '_', '.', '-'",
                    validate::USERNAME_MIN,
                    validate::USERNAME_MAX
                ),
            });
        }
    }
    if let Some(language) = &update.language {
        if !validate::valid_language(language) {
            errors.push(FieldError {
                field: "language".to_string(),
                message: "language must be a two letter ISO 639-1 code, e.g. \"en\"".to_string(),
            });
        }
    }
    if let Some(picture_url) = &update.picture_url {
        if !validate::valid_picture_url(picture_url, owner_id) {
            errors.push(FieldError {
                field: "picture_url".to_string(),
                message: "picture_url must be an http/https URL or your own uploaded picture path"
                    .to_string(),
            });
        }
    }
    if let Some(password) = &update.password {
        for problem in validate::password_problems(password) {
            errors.push(FieldError {
                field: "password".to_string(),
                message: problem,
            });
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::validation(errors))
    }
}

fn map_multipart_err(err: axum::extract::multipart::MultipartError) -> ApiError {
    if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::PayloadTooLarge
    } else {
        ApiError::BadRequest(err.to_string())
    }
}

/// PUT /users/{id}/picture: multipart upload of a PNG, JPEG or WebP image,
/// max 2 MB. The image is decoded, checked and re-encoded as PNG.
pub async fn upload_picture(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(id): ApiPath<i64>,
    ApiMultipart(mut multipart): ApiMultipart,
) -> ApiResult<Json<PictureResponse>> {
    if auth.id != id {
        return Err(ApiError::Forbidden);
    }
    let user = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("user not found".to_string()))?;

    let mut data: Option<Vec<u8>> = None;
    while let Some(mut field) = multipart.next_field().await.map_err(map_multipart_err)? {
        if field.name() != Some("file") {
            continue;
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(map_multipart_err)? {
            if bytes.len() + chunk.len() > picture::MAX_PICTURE_BYTES {
                return Err(ApiError::PayloadTooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        data = Some(bytes);
        break;
    }
    let bytes = data.ok_or_else(|| ApiError::BadRequest("missing file field".to_string()))?;

    let url = picture::store(&state.config, id, bytes).await?;

    if let Err(err) =
        sqlx::query("UPDATE users SET profile_picture_url = $1, updated_at = now() WHERE id = $2")
            .bind(&url)
            .bind(id)
            .execute(&state.pool)
            .await
    {
        picture::remove(&state.config, id, &url).await;
        return Err(ApiError::from(err));
    }

    // Remove the previous file after the database points at the new one.
    if let Some(old_url) = &user.profile_picture_url {
        if old_url != &url {
            picture::remove(&state.config, id, old_url).await;
        }
    }

    Ok(Json(PictureResponse { picture_url: url }))
}

/// DELETE /users/{id}/picture: removes the profile picture.
pub async fn delete_picture(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<StatusCode> {
    if auth.id != id {
        return Err(ApiError::Forbidden);
    }
    let user = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("user not found".to_string()))?;
    sqlx::query("UPDATE users SET profile_picture_url = NULL, updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    if let Some(old_url) = &user.profile_picture_url {
        picture::remove(&state.config, id, old_url).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
