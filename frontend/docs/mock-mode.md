# Mock mode (no backend needed)

```bash
npm run dev:mock      # or VITE_USE_MOCKS=true in .env
```

Mock Service Worker (`src/mocks/`) answers the whole API from in-memory fake data. Log in with `demo` / `Password1`
(also `alice`, `bob`). Data resets on page reload.

- **Data:** 120 movies (24 real public-domain titles + generated ones, generated SVG covers), genres, comments, 3 users.
- **Latency:** `GET /movies` waits 500 ms (`MOVIES_DELAY_MS` in `handlers.ts`) so loading states and infinite scroll are visible.
- **Session emulation:** a *normal* cookie (a page script cannot create HttpOnly cookies — the only difference from the real
  backend). The CSRF rule is enforced exactly like the real backend: a missing/wrong `X-CSRF-Token` gets `403`.
- **Implemented:** auth, users (incl. picture upload with 413/415), movies (search/sort/filter/pagination, watched, status,
  subtitles), comments (CRUD with ownership checks). The video stream is **not** mocked (the player stays a placeholder).
- **Not available:** Omniauth buttons (MSW cannot intercept page navigations).
- **Dev only:** gated on `import.meta.env.DEV`, so it is tree-shaken out of production builds.

Adding an endpoint: update `../../openapi.yaml` → `npm run gen:api` → add a handler in `src/mocks/handlers.ts`
(use `authUser(request)` for the caller; return `err(status, code, message)` for errors).
