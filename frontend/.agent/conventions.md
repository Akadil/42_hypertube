# Code conventions

Architecture rules (layers, public APIs, slices) are in [../docs/architecture.md](../docs/architecture.md) and are
**enforced by lint**. This file covers everything else.

## Naming and files
- Slice folders: `kebab-case` (`movie-search`). Components: `PascalCase.tsx`. Hooks/utilities: `camelCase.ts`
  (`useMovieFilters.ts`). Tests: `<file>.test.ts(x)` beside the file. Types in `model/types.ts`.
- **Named exports** everywhere (no default exports). Pages export a named component (`LoginPage`); the router adapts it for `lazy`.
- One public entry per slice: `index.ts` re-exports only what other layers need (plus `locales`). Use `export type` for types
  (`verbatimModuleSyntax` is on).
- Comments explain *why*, not *what*. Keep the existing short doc-comment style on non-obvious functions.

## React / TypeScript
- Strict TS. No `any`; narrow `unknown` (e.g. `err instanceof ApiError`). Derive types from the generated API schema
  (`Schemas['User']`) instead of redefining them.
- Don't sync state with effects when it can be derived during render (oxlint flags `set-state-in-effect`). Effects are for
  external systems (observers, subscriptions, network).
- Server data goes through TanStack Query (`useQuery`/`useInfiniteQuery`) with keys defined next to the API in the entity
  (`movieKeys`, `userKeys`). Pass `signal` to requests so they cancel.
- Local UI state stays local. Cross-cutting state: only the session (`useAuth`). URL is the source of truth for shareable
  state (library filters).
- Error handling: expected failures (4xx) are handled where they occur and mapped to messages; unexpected render errors fall to
  `ErrorBoundary`.

## API calls
- Only through `shared/api` `request()`; endpoint functions live in the owning slice's `api/` (`movieApi`, `userApi`,
  `sessionApi`, `authApi`). Never call `fetch` from components. The client adds CSRF, `credentials: 'same-origin'`, error mapping.
- Auth endpoints pass `skipAuthHandling: true` (a 401 there is an answer, not an expired session).
- API shape changes start in `../../openapi.yaml`, then `npm run gen:api`.

## Forms and validation
- Client validation is UX only (`shared/lib/validation.ts` rules); the server is the source of truth, and its field errors
  (`ApiError.fields`) are displayed under the matching input.
- Use `FormField`/`SubmitButton`/`FormMessage` from `shared/ui`. Trim text inputs before sending. `noValidate` on forms so our
  messages (translated) are shown, not the browser's.
- File uploads: check type + size client-side, show specific messages for `413`/`415`.

## i18n
- Never hard-code user-visible text. `useTranslation()` + keys from the owning slice's `locales`.
- Add every key to **both** `en.json` and `fr.json` (a test fails otherwise). New top-level namespace → unique across slices.
- Dates/numbers: format with the active language (`Intl`), not manual strings.

## Styling and UI
- Tailwind utility classes; dark theme; mobile-first (grid columns grow with breakpoints). Layout = header + main + footer.
- Accessibility: every input has a label; errors use `role="alert"`; status messages `role="status"`; images that are
  decorative get `alt=""`; interactive elements are real `<button>`/`<a>`; keep visible focus styles.
- Lists of media use lazy `<img loading="lazy">`.

## Security (eliminatory — a single breach fails the project)
- Never `dangerouslySetInnerHTML`, `innerHTML`, `eval`, or building HTML from user text. React escaping is the defence;
  keep it that way (comments, usernames, profile info are all user text).
- Never store credentials/tokens in `localStorage`/`sessionStorage`/JS-readable cookies. `localStorage` is only for the language.
- Redirect targets from user-controlled input go through `safeRedirect`. External links need `rel="noopener noreferrer"`.
- No secrets in `VITE_*` variables (they ship to the browser).
- Keep the CSP working: no inline scripts/styles, no new external origins without updating `security-headers.conf`.

## Tests
See [../docs/testing.md](../docs/testing.md). Use `mockApi` + `renderApp`; assert on what the user reads; never `vi.mock`
an entity module.
