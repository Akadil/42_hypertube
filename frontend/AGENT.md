# Hypertube frontend — agent entry point

React 19 + Vite + TypeScript + Tailwind SPA for the 42 "Hypertube" project (search and watch legally distributable
torrent videos). Backend is a separate, **not yet started** project; the API contract is `../openapi.yaml`.
You are working in `frontend/`. Keep this file short: details live in `docs/` and `.agent/`.

## Commands (run in `frontend/`)

| | |
|---|---|
| `npm run dev:mock` | dev server with a fake API, no backend needed (log in `demo` / `Password1`) |
| `npm run dev` | dev server, `/api` proxied to the backend |
| `npm run check` | lint + tests + build — **run before saying something is done** |
| `npm run gen:api` | regenerate API types from `../openapi.yaml` after any spec change |

## Read before working

- **Always:** [.agent/working-agreement.md](.agent/working-agreement.md) (how the user wants you to work, definition of done)
  and [docs/roadmap.md](docs/roadmap.md) (status, next steps, open decisions).
- **Writing code:** [.agent/conventions.md](.agent/conventions.md) and [docs/architecture.md](docs/architecture.md).
- **Anything odd with tooling/tests:** [.agent/gotchas.md](.agent/gotchas.md).
- **When relevant:** [docs/auth.md](docs/auth.md) · [docs/testing.md](docs/testing.md) · [docs/mock-mode.md](docs/mock-mode.md) ·
  [docs/backend-expectations.md](docs/backend-expectations.md) · [docs/deployment.md](docs/deployment.md).

## Rules that matter most

1. **Architecture is lint-enforced** (Feature-Sliced Design: `app → pages → features → entities → shared`; no imports between
   slices of one layer; cross-slice imports only via `index.ts`). Fix the code, never loosen the rules.
2. **Security is eliminatory** for the school project: no credentials in browser storage (sessions are HttpOnly cookies +
   CSRF), no HTML injection, validate forms and uploads, no secrets in git. Console must be free of errors/warnings.
3. **Restate and get agreement before big changes**; never commit unless asked; be honest about what was and wasn't verified.
4. API changes start in `../openapi.yaml`; strings go in both `en.json` and `fr.json` of the owning slice; behaviour gets a test.

## Status in one line
Auth, library, profiles, i18n, error boundary, tests (95), mock mode and the Docker/nginx setup are done; the **video page is
the next feature** (currently a placeholder). Nothing is committed yet; nothing has been tried in a real browser.
