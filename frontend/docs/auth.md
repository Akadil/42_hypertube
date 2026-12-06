# Authentication

The browser **never handles a credential**. It is authenticated by an HttpOnly session cookie set by the backend; no token
is stored in `localStorage`/`sessionStorage` or readable by JavaScript, so an XSS bug cannot steal the session.
Full contract: *Authentication* section of [../../openapi.yaml](../../openapi.yaml).

## The cookies

| Cookie | Attributes | Purpose |
|---|---|---|
| `hypertube_session` | `HttpOnly; Secure; SameSite=Lax; Path=/`, no `Domain` | opaque server-side session id |
| `csrf_token` | `Secure; SameSite=Lax; Path=/` (JS-readable) | CSRF double-submit value |

`SameSite=Lax` (not `Strict`) is deliberate: a `Strict` cookie is not sent on the redirect back from an Omniauth provider,
so the user would look logged out right after signing in with 42/GitHub.

## Flows

- **Startup:** `AuthProvider` calls `GET /users/me`; `200` → logged in, `401` → anonymous. `loading` is true until it answers.
- **Login / register:** the server sets both cookies and returns the `User`. Register already logs in (no second call).
  The server must issue a **fresh session id on every login** (no session fixation).
- **Logout:** `POST /auth/logout` destroys the server session and expires both cookies. The client clears its state and the
  entire query cache regardless of whether the call succeeded.
- **Expired session:** any non-auth request answering `401` triggers the global handler → user cleared, cache cleared, route
  guard sends them to `/login` and back to where they were (path + query kept). Auth endpoints opt out with `skipAuthHandling`.
- **Omniauth:** full-page navigation to `/api/auth/oauth/{provider}`. The backend redirects to `/` with cookies set, or to
  `/login?error=oauth` on failure. No token ever appears in a URL.
- **Post-login redirect** only accepts in-app paths (`safeRedirect`: blocks `//evil.com`, absolute URLs, `javascript:`).

## CSRF

For requests authenticated by the cookie, every unsafe method (`POST/PUT/PATCH/DELETE`) must send the `csrf_token` cookie
value in the `X-CSRF-Token` header. `shared/api/client.ts` does this automatically. Mismatch → `403 csrf_failed`.
Not needed for GET, for `/auth/*` unauthenticated endpoints, or for bearer-token clients.

## Same origin

Frontend and API share one origin (Vite proxy `/api` in dev, nginx in prod), so there is no CORS and the cookie is first-party.
`fetch` uses `credentials: 'same-origin'`.

## Third-party API clients

`POST /oauth/token` (client credentials) + `Authorization: Bearer` exist only because the subject requires an OAuth2 API.
The web app does not use them.
