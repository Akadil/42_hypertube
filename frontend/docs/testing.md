# Testing

Vitest + Testing Library + jsdom. Run `npm test` (once) or `npm run test:watch`. `npm run check` runs lint + tests + build.

## Principles
- Tests live **next to the code** (`Thing.test.ts(x)`), inside the slice they cover.
- Test **behaviour users see**, not implementation: real providers, real English translations (loaded in `src/test/setup.ts`),
  queries by role/label/text.
- The network is the only thing faked: stub `fetch` with `mockApi`.
- Security-relevant behaviour gets a test (CSRF header, 401 handling, open-redirect protection, error mapping).

## Helpers (`src/test/`)
- `setup.ts` — jest-dom matchers, RTL cleanup, loads the real translations, resets cookies/localStorage after each test.
- `api.ts` — `mockApi({ 'GET /users/me': () => json(...), ... })` routes by `"METHOD /path"` (no `/api` prefix) and fails on
  unexpected requests. Handlers are **factories** (a `Response` body can only be read once). Also `json`, `noContent`, `pending`.
- `render.tsx` — `renderApp(ui, { route })` wraps the query client, `AuthProvider` and a `MemoryRouter`.

## Don't
- Don't `vi.mock('@/entities/...')`: the setup file already loaded the real modules, so the mock is ignored. Use `mockApi`.
- Don't reuse one `Response` across calls.

## Covered today
API client · session lifecycle (start, login, logout, failed logout, expired session) · route guards · login form states ·
`safeRedirect` · validation rules · `useDebounced` · `MovieCard` · filter parsing (`useMovieFilters`) · `ErrorBoundary` ·
`mergeLocales` · en/fr key parity.

## Gaps
Library list (infinite scroll), profile form + picture upload, language switcher, register/forgot/reset forms, mock server.
