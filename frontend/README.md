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

## Architecture (Feature-Sliced Design)

Code is organised by **feature**, not by file type, in layers that may only depend downwards:

```
app  →  pages  →  features  →  entities  →  shared
```

```
src/
├── app/                 # wiring only: providers, router + guards, layout, i18n assembly, entry (main.tsx)
├── pages/               # one slice per route; composes features/entities, owns no business logic
│   └── login/ register/ forgot-password/ reset-password/ library/ movie/ profile/ user-profile/ not-found/
├── features/            # user actions with a purpose
│   ├── auth/            #   login / register / forgot / reset forms, OAuth buttons, logout
│   ├── movie-search/    #   search box, sort + filter bar, URL-synced filter state
│   ├── edit-profile/    #   profile form, picture upload
│   └── change-language/ #   language switcher
├── entities/            # business objects: data + how they look
│   ├── user/            #   types, API, session (AuthProvider / useAuth), Avatar
│   └── movie/           #   types, API, infinite-list query, MovieCard
├── shared/              # no business knowledge
│   ├── api/ ui/ lib/ i18n/   # fetch client + generated types, form controls, helpers, i18n core
└── mocks/               # dev-only fake API (MSW), outside the app layers
```

A slice is a folder with an `index.ts` (its **public API**) and optional segments:
`ui/` components, `model/` hooks + state + types, `api/` requests, `lib/` helpers, `locales/` its translations.

### Rules (enforced by `npm run lint:arch`)
1. A layer imports only from layers **below** it (`features` may use `entities` and `shared`, never `pages`).
2. Slices of the same layer **never import each other** (`features/auth` ↛ `features/edit-profile`).
   Shared needs? Move the piece down a layer.
3. Import another slice only through its **public API**: `@/entities/user` ✅, `@/entities/user/ui/Avatar` ❌.
4. Inside a slice use relative imports; across slices use the `@/` alias (= `src/`).
5. Each slice owns its **translations** (`locales/en.json`, `fr.json`, exported as `locales`); `app/i18n.ts` merges
   them and fails fast on duplicate namespaces. Shared strings (`common`, `validation`, `errors`) live in `shared/i18n`.
6. Pages are lazy-loaded (one chunk per route) in `app/router/AppRouter.tsx`.

**Adding a feature:** create `features/<name>/{ui,model,api,locales}/` + `index.ts`, export only what pages need, register
its `locales` in `app/i18n.ts`, compose it in a page. The lint fails if a rule is broken.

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

### Auth contract with the backend
The browser never handles a credential. Full spec: *Authentication* section of [../openapi.yaml](../openapi.yaml).

- **Session cookie:** login, register and the Omniauth callback set `hypertube_session`
  (`HttpOnly; Secure; SameSite=Lax; Path=/`, no `Domain`). JavaScript cannot read it, so XSS cannot steal it,
  and `<video>` / `<track>` requests are authenticated automatically.
- **CSRF (double-submit cookie):** the server also sets a readable `csrf_token` cookie; the API client
  ([src/shared/api/client.ts](src/shared/api/client.ts)) copies it into `X-CSRF-Token` on POST / PUT / PATCH / DELETE.
- **Session check:** on load the app calls `GET /users/me`; 401 means logged out. A 401 on any later call
  clears the user and cached data, and the route guard sends them to `/login` (then back where they were).
- **Omniauth:** full-page navigation to `/api/auth/oauth/{provider}`. The backend redirects to `/` with the
  cookies set, or to `/login?error=oauth` on failure. No token ever appears in a URL.
- **Same origin:** the frontend and API are served from one origin (Vite proxy in dev, nginx in prod), so
  no CORS or cross-site cookies are involved.
- **Third-party API clients** use `POST /oauth/token` + `Authorization: Bearer`; the web app does not.

### Testing
Vitest + Testing Library + jsdom. Tests live **next to the code** (`Thing.test.ts(x)`), run against the real
providers with `fetch` stubbed by `mockApi` ([src/test/api.ts](src/test/api.ts)), and assert what users read
(real English translations are loaded in [src/test/setup.ts](src/test/setup.ts)). What is covered:
API client (CSRF header, 401 handling, error mapping), session lifecycle, route guards, login form states, open-redirect
protection, form validation rules, debounce, movie card, filter parsing, error boundary, and that **English and French
have identical translation keys**. Add a test with every behaviour you add; `renderApp` ([src/test/render.tsx](src/test/render.tsx))
gives you the providers.

### Production hardening (nginx)
[nginx.conf](nginx.conf) + [security-headers.conf](security-headers.conf) ship with the Docker image: strict CSP
(`default-src 'self'`, no inline scripts, `object-src 'none'`, `frame-ancestors 'none'`), `nosniff`, referrer and
permissions policies, COOP/CORP, hashed assets cached immutably, `index.html` never cached, `server_tokens off`.
HSTS is deliberately **not** set here: enable it where TLS terminates. If you add an external image host, analytics or
fonts, allow it explicitly in the CSP. The Vite dev server is not covered by the CSP (it needs inline scripts for hot reload).

### Running without the backend (mock mode)
```bash
npm run dev:mock     # or set VITE_USE_MOCKS=true in .env
```
Serves the whole API from in-memory fake data via Mock Service Worker (`src/mocks/`, development builds only — not included in production bundles).
The mock emulates the session with a *normal* cookie (a page script cannot create HttpOnly cookies) and enforces
the same CSRF rule as the real backend. Omniauth buttons need the real backend (MSW does not intercept page navigations). Log in with
`demo` / `Password1` (also `alice`, `bob`). Data resets on page reload. Dev only — never enabled in production builds unless the flag is set.
