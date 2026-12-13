use axum::{extract::State, http::StatusCode, Json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    auth::{
        dto::{
            AuthResponse, ForgotPasswordRequest, LoginRequest, RegisterRequest,
            ResetPasswordRequest,
        },
        extractor::{AuthUser, PeerIp},
        password, session, token, validate,
    },
    error::{ApiError, ApiResult, FieldError},
    extract::ApiJson,
    state::AppState,
    users::{dto::UserResponse, model::NewUser, repo},
};

/// Rate limit for login and password reset requests: 5 per minute per
/// action, client IP and account name.
const AUTH_RATE_LIMIT: u32 = 5;
const AUTH_RATE_WINDOW_SECS: u64 = 60;

fn rate_limit_key(action: &str, peer: PeerIp, account: &str) -> String {
    let ip = peer
        .0
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "?".to_string());
    format!("{action}:{ip}:{account}")
}

fn check_rate_limit(state: &AppState, key: String) -> Result<(), ApiError> {
    let allowed = state.rate_limiter.allow(
        &key,
        AUTH_RATE_LIMIT,
        std::time::Duration::from_secs(AUTH_RATE_WINDOW_SECS),
    );
    if allowed {
        Ok(())
    } else {
        Err(ApiError::TooManyRequests)
    }
}

fn validate_register(req: &RegisterRequest) -> Result<(), ApiError> {
    let mut errors = validate::field_errors(req).err().unwrap_or_default();
    for (field, value) in [
        ("email", &req.email),
        ("username", &req.username),
        ("first_name", &req.first_name),
        ("last_name", &req.last_name),
        ("password", &req.password),
    ] {
        if !validate::no_control_chars(value) {
            errors.push(FieldError {
                field: field.to_string(),
                message: "must not contain control characters".to_string(),
            });
        }
    }
    for (field, value) in [
        ("first_name", &req.first_name),
        ("last_name", &req.last_name),
    ] {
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
    if !validate::valid_username(&req.username) {
        errors.push(FieldError {
            field: "username".to_string(),
            message: format!(
                "username must be {} to {} characters of letters, digits, '_', '.', '-'",
                validate::USERNAME_MIN,
                validate::USERNAME_MAX
            ),
        });
    }
    if let Some(language) = &req.language {
        if !validate::valid_language(language) {
            errors.push(FieldError {
                field: "language".to_string(),
                message: "language must be a two letter ISO 639-1 code, e.g. \"en\"".to_string(),
            });
        }
    }
    for problem in validate::password_problems(&req.password) {
        errors.push(FieldError {
            field: "password".to_string(),
            message: problem,
        });
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::validation(errors))
    }
}

pub async fn register(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<RegisterRequest>,
) -> ApiResult<(StatusCode, Json<UserResponse>)> {
    validate_register(&req)?;
    let password_hash = password::hash_password_async(req.password).await?;
    let new_user = NewUser {
        email: req.email.trim().to_ascii_lowercase(),
        username: req.username,
        password_hash: Some(password_hash),
        first_name: req.first_name.trim().to_string(),
        last_name: req.last_name.trim().to_string(),
        language: req.language.unwrap_or_else(|| "en".to_string()),
    };
    let user = repo::create(&state.pool, &new_user).await.map_err(|err| {
        if repo::is_unique_violation(&err) {
            ApiError::Conflict("email or username already taken".to_string())
        } else {
            ApiError::from(err)
        }
    })?;
    Ok((StatusCode::CREATED, Json(UserResponse::owner(&user))))
}

pub async fn login(
    State(state): State<AppState>,
    peer: PeerIp,
    ApiJson(req): ApiJson<LoginRequest>,
) -> ApiResult<Json<AuthResponse>> {
    // Login documents 400 (not 422) for malformed bodies.
    if req.username.is_empty()
        || req.password.is_empty()
        || !validate::no_control_chars(&req.username)
    {
        return Err(ApiError::BadRequest(
            "username and password are required".to_string(),
        ));
    }
    check_rate_limit(&state, rate_limit_key("login", peer, &req.username))?;

    let Some(user) = repo::by_username(&state.pool, &req.username).await? else {
        password::verify_dummy_async(req.password).await;
        return Err(ApiError::Unauthorized);
    };
    let Some(hash) = user.password_hash.clone() else {
        password::verify_dummy_async(req.password).await;
        return Err(ApiError::Unauthorized);
    };
    if !password::verify_password_async(hash, req.password).await? {
        return Err(ApiError::Unauthorized);
    }
    let (token, expires_in) = issue_user_token(&state, user.id).await?;
    Ok(Json(AuthResponse {
        access_token: token,
        token_type: "Bearer".to_string(),
        expires_in,
        user: UserResponse::owner(&user),
    }))
}

/// Issues a JWT backed by a fresh session row.
pub async fn issue_user_token(state: &AppState, user_id: i64) -> Result<(String, i64), ApiError> {
    let (session_id, _) =
        session::create(&state.pool, user_id, state.config.session_ttl_secs).await?;
    token::issue(
        &state.config.session_secret,
        format!("user:{user_id}"),
        session_id,
        state.config.session_ttl_secs,
    )
}

pub async fn logout(State(state): State<AppState>, auth: AuthUser) -> ApiResult<StatusCode> {
    session::revoke(&state.pool, auth.jti).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Always answers 202 so the endpoint cannot be used to enumerate emails.
pub async fn forgot_password(
    State(state): State<AppState>,
    peer: PeerIp,
    ApiJson(req): ApiJson<ForgotPasswordRequest>,
) -> ApiResult<StatusCode> {
    let mut errors = validate::field_errors(&req).err().unwrap_or_default();
    if !validate::no_control_chars(&req.email) {
        errors.push(FieldError {
            field: "email".to_string(),
            message: "must not contain control characters".to_string(),
        });
    }
    if !errors.is_empty() {
        return Err(ApiError::validation(errors));
    }
    let email = req.email.trim().to_ascii_lowercase();
    check_rate_limit(&state, rate_limit_key("forgot", peer, &email))?;

    if let Some(user) = repo::by_email(&state.pool, &email).await? {
        sqlx::query("DELETE FROM password_reset_tokens WHERE expires_at < now()")
            .execute(&state.pool)
            .await?;
        let raw_token = Uuid::new_v4().to_string();
        let token_hash = format!("{:x}", Sha256::digest(raw_token.as_bytes()));
        let expires_at =
            chrono::Utc::now() + chrono::Duration::seconds(state.config.reset_token_ttl_secs);
        sqlx::query(
            "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)",
        )
        .bind(user.id)
        .bind(&token_hash)
        .bind(expires_at)
        .execute(&state.pool)
        .await?;
        let base_url = state.config.app_base_url.trim_end_matches('/');
        let link = format!("{base_url}/reset-password?token={raw_token}");
        state.mailer.send_password_reset(&user.email, &link).await?;
    }
    Ok(StatusCode::ACCEPTED)
}

pub async fn reset_password(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<ResetPasswordRequest>,
) -> ApiResult<StatusCode> {
    let mut errors = validate::field_errors(&req).err().unwrap_or_default();
    if !validate::no_control_chars(&req.password) {
        errors.push(FieldError {
            field: "password".to_string(),
            message: "must not contain control characters".to_string(),
        });
    }
    for problem in validate::password_problems(&req.password) {
        errors.push(FieldError {
            field: "password".to_string(),
            message: problem,
        });
    }
    if !errors.is_empty() {
        return Err(ApiError::validation(errors));
    }

    let token_hash = format!("{:x}", Sha256::digest(req.token.as_bytes()));
    // Pre-check before spending Argon2 work on bogus tokens.
    let valid: Option<(i64,)> = sqlx::query_as(
        "SELECT user_id FROM password_reset_tokens
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(&token_hash)
    .fetch_optional(&state.pool)
    .await?;
    if valid.is_none() {
        return Err(ApiError::BadRequest("invalid or expired token".to_string()));
    }

    let password_hash = password::hash_password_async(req.password).await?;

    // Atomically consume the token, update the password and drop all sessions.
    let mut tx = state.pool.begin().await?;
    let consumed: Option<(i64,)> = sqlx::query_as(
        "UPDATE password_reset_tokens SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id",
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((user_id,)) = consumed else {
        return Err(ApiError::BadRequest("invalid or expired token".to_string()));
    };
    sqlx::query("UPDATE users SET password_hash = $1, updated_at = now() WHERE id = $2")
        .bind(&password_hash)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    session::revoke_all_for_user(&mut *tx, user_id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
