# What the frontend expects from the backend

Everything below is part of the contract in [../../openapi.yaml](../../openapi.yaml); this list is the frontend's point of view.

## Sessions and security
- Login, register and the Omniauth callback set `hypertube_session` (HttpOnly) and `csrf_token`, per [auth.md](auth.md).
- Fresh session id on every login; logout destroys the session server-side.
- Reject unsafe cookie-authenticated requests without a matching `X-CSRF-Token` with `403 csrf_failed`.
- Omniauth: `GET /auth/oauth/{provider}` redirects to the provider; the callback redirects to `/` on success or
  `/login?error=oauth` on failure. At least `42` + one other provider (the UI currently offers `42` and `github`).
- `429` on login/forgot-password abuse (the login form shows a dedicated message).
- The email is returned **only** to the profile owner (`GET /users/{id}`).
- Validate everything server-side (the client checks are UX only): forms, comments (≤ 2000 chars), uploads (type, size, content).

## Responses the UI depends on
- Errors: `{ code, message }`; validation errors `422` with `errors: [{ field, message }]` (shown under the matching field).
  `409` for duplicate username/email (message shown on the form).
- `GET /movies` returns `{ items, page, limit, has_more }`; `has_more` drives infinite scroll. Anonymous callers get the
  front page only; search/sort/filter require a session.
- Sorting: default `name` when `query` is present, otherwise `popularity`.
- `GET /movies/genres` feeds the genre filter.
- Profile picture: `picture_url` must be loadable by the browser (same origin or `data:`/`blob:` — the CSP is
  `img-src 'self' data: blob:`). Uploads are `multipart/form-data`, PNG/JPEG/WebP ≤ 2 MB (`413`/`415` are shown specially).
- Language preference: `User.language` (ISO 639-1, default `en`) is applied on login and saved when changed in the header.

## Video (not built in the UI yet — see [roadmap.md](roadmap.md))
- `GET /movies/{id}/stream` authenticated by the cookie (used directly as `<video src>`), **HTTP range requests** supported,
  `503` + `Retry-After` while not enough is buffered, non-browser formats (mkv minimum) converted on the fly.
- `GET /movies/{id}/status` for progress/peers while the torrent starts.
- `GET /movies/{id}/subtitles/{lang}` as WebVTT, cookie-authenticated (used directly as `<track src>`).
- `PUT/DELETE /movies/{id}/watched` per user.

## Deployment assumptions
- nginx proxies `/api/` to a service named `backend` on port 3000 (see [deployment.md](deployment.md)); `client_max_body_size`
  is 3 MB (pictures are 2 MB). Streaming responses must not be buffered (`proxy_buffering off`).
