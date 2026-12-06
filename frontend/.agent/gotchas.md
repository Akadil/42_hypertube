# Gotchas

Things that already cost time. Check here before debugging odd tooling behaviour.

## Tooling and versions
- **TypeScript is pinned to 5.9** (the Vite template ships 7; `openapi-typescript` needs 5). Don't bump it casually.
- **ESLint is pinned to 9** (v10 conflicts with the peer range of `eslint-import-resolver-typescript`). ESLint is used only
  for `eslint-plugin-boundaries`; all other linting is oxlint.
- **MSW is v3**: the `worker.start` option is `onUnhandledFrame` (not `onUnhandledRequest`).
- `eslint-plugin-boundaries` v7 has a new API (`boundaries/dependencies` with `policies`); old tutorials (`element-types`,
  `entry-point`) don't apply. Public-API enforcement uses `fileInternalPath`. Verify rule changes by planting a violation.
- oxlint warns on `react/only-export-components`: keep contexts/hooks in separate files from providers.
- `URLSearchParams.keys()` isn't in the configured TS lib — use `toString()` or `get`.

## Running things
- The user often has their **own dev server on :5173**. Don't kill it. For smoke tests:
  `VITE_USE_MOCKS=true npx vite --port 5199 --bypass-lock`, then stop only your process.
- Mock mode only runs under `vite dev` (`import.meta.env.DEV`); a production build has no mocks.
- The Docker CLI exists but **the daemon was not running**; the nginx files were never validated (see `docs/deployment.md`).
- Nothing has been run in a **real browser** yet — only compile, lint, unit tests and dev-server module fetches. Say so.

## Tests
- `vi.mock('@/entities/user')` is **ignored**: `src/test/setup.ts` imports `@/app/i18n`, which loads the real modules first.
  Use `mockApi` and the real providers.
- A `Response` body can be read only once → `mockApi` handlers must be factories; use `mockImplementation(async () => json(...))`
  when one stub serves several calls.
- jsdom keeps cookies between tests in a file; `setup.ts` clears them after each test.

## Shell / environment
- `frontend/.env` is permission-protected; reading it is denied. Use `.env.example`.
- zsh: unquoted globs such as `--include=*.ts` fail with "no matches found" — quote them or use `-e`.
- Prefer absolute paths; `cd` state can surprise. Create a directory immediately before writing into it
  (an earlier `find -empty -delete` removed directories that were about to be used).
- No `pdftotext`/poppler. The subject PDF can be read on macOS with a small Swift `PDFKit` script
  (`PDFDocument(url:).string`). A subject summary relevant to the frontend is in `../README.md`.
- git: after `git rm --cached`, the working copy may still exist — check `git status` before assuming a file is gone.
