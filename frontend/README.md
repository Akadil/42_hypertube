# Hypertube — Frontend

Client side of Hypertube: a responsive web app to register, browse/search legally distributable videos, and watch them in an integrated player streamed from the backend (BitTorrent on the server side).

> Any language / framework / library is allowed (except libraries that create a video stream from a torrent, e.g. `webtorrent`, `pulsar`, `peerflix`). Must work on the **latest Firefox and Chrome**.

## General requirements
- Decent layout with at least a **header, main section, and footer**.
- **Responsive**: usable on a mobile phone, acceptable layout on small resolutions.
- **All forms validated** (client-side UX validation, with the backend as the source of truth).
- **Secure**: never inject unsanitized user content as HTML (comments, profile info, usernames); no inline user-controlled JS.
- **No errors, warnings or notices in the browser console** (eliminatory).
- No secrets in the repo — config/keys go in a git-ignored `.env`; provide `.env.example`.

## Pages & features

### User interface
- **Register**: email, username, last name, first name, password (with validation/strength feedback).
- **Login**: username + password, plus **OAuth buttons** (42 + at least one other provider).
- **Forgot / reset password** flow (request email, then set new password via link).
- **Logout** in one click, available from every page (header).
- **Language selection**: user's preferred language, defaults to **English** (i18n for the UI).
- **My profile**: edit email, profile picture (validated upload), and information.
- **Other users' profiles**: picture + info, **email never displayed**.

### Library (authenticated users only)
- **Search field** + **thumbnail grid**.
- Search results: thumbnails **sorted by name**.
- No search: most popular videos from external sources.
- Each thumbnail shows: **name, production year (if any), IMDb/OMDb/TMDb rating (if any), cover image**.
- **Watched vs. unwatched** visually distinguished.
- **Infinite scroll**: next page loads asynchronously on scroll — **no "next page" link/button**.
- **Sort & filter**: name, genre, rating, production year, etc.

### Video page (authenticated users only)
- Integrated **video player** (streams while the server downloads).
- Details: summary, cast (at least producer, director, main cast), year, length, IMDb grade, cover image, etc.
- **Subtitles** selectable in the player (English, plus the user's preferred language when available).
- Loading / buffering states while the torrent starts on the server.
- **Comments**: list of previous comments + form to post a new one (escape content on render).

## Security checklist (eliminatory)
- [ ] Escape / sanitize all user-generated content (XSS)
- [ ] Validate every form and every file upload (type, size)
- [ ] Protected routes redirect unauthenticated users to login
- [x] No credential in JS-readable storage (HttpOnly session cookie + CSRF token)
- [x] Logout destroys the session server-side and clears client state/cache
- [x] Content-Security-Policy + security headers in [security-headers.conf](security-headers.conf) (no inline scripts, same-origin only)
- [x] Error boundary: a render crash shows a recovery screen, not a blank page
- [ ] No credentials or API keys committed

## Architecture

Feature-Sliced Design: `app → pages → features → entities → shared`, enforced by `npm run lint:arch`.
See [docs/architecture.md](docs/architecture.md) for the structure, the import rules and how to add a feature.

## Backend contract
The frontend consumes the backend REST API (see [../backend/README.md](../backend/README.md)): `/oauth/token`, `/users`, `/users/:id`, `/movies`, `/movies/:id`, `/comments`, `/comments/:id`, `/movies/:id/comments`, plus the auth, search and streaming endpoints.

## Checklist
- [ ] Header / main / footer layout, mobile responsive
- [ ] Register, login, OAuth (42 + one), reset password, logout
- [ ] Language preference (default English)
- [ ] Profile edit + public profiles (no email)
- [ ] Search, sort, filter, thumbnails, watched indicator
- [ ] Infinite scroll pagination
- [ ] Video page: player, details, subtitles, comments
- [ ] Works on latest Firefox & Chrome, clean console

## Getting started

Stack: React 19 + Vite + TypeScript + Tailwind CSS 4, react-router, react-i18next, TanStack Query.

```bash
cp .env.example .env     # git-ignored
npm install
npm run dev              # http://localhost:5173, /api is proxied to VITE_API_PROXY_TARGET
npm run gen:api          # regenerate src/shared/api/schema.d.ts from ../openapi.yaml
npm run lint             # oxlint (code) + eslint-plugin-boundaries (architecture)
npm test                # Vitest (unit + component tests), `npm run test:watch` while developing
npm run build
npm run check            # lint + test + build: run before every push / in CI
docker build -t hypertube-frontend .   # nginx image (SPA + /api proxy)
```

## More documentation

| | |
|---|---|
| [docs/auth.md](docs/auth.md) | HttpOnly cookie session + CSRF; the browser never handles a credential |
| [docs/backend-expectations.md](docs/backend-expectations.md) | What the frontend assumes the backend does |
| [docs/testing.md](docs/testing.md) | Test conventions and helpers |
| [docs/mock-mode.md](docs/mock-mode.md) | Run without a backend (`npm run dev:mock`, log in `demo` / `Password1`) |
| [docs/deployment.md](docs/deployment.md) | Docker, nginx, CSP and security headers |
| [docs/roadmap.md](docs/roadmap.md) | Status, next steps, open decisions |
| [AGENT.md](AGENT.md) | Entry point for AI coding agents (+ [.agent/](.agent/)) |
