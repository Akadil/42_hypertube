# Architecture — Feature-Sliced Design

Code is organised by **feature**, not by file type, in layers that depend only **downwards**:

```
app  →  pages  →  features  →  entities  →  shared
```

```
src/
├── app/        wiring only: providers, router + guards, layout, i18n assembly, main.tsx
├── pages/      one slice per route; composes features/entities, owns no business logic
├── features/   user actions with a purpose: auth, movie-search, edit-profile, change-language
├── entities/   business objects (data + how they look): user (incl. session), movie
├── shared/     no business knowledge: api, ui, lib, i18n
├── mocks/      dev-only fake API (MSW), outside the app layers
└── test/       shared test helpers (setup, mockApi, renderApp)
```

A **slice** is a folder with an `index.ts` (its public API) plus optional segments:
`ui/` components · `model/` hooks, state, types · `api/` requests · `lib/` helpers · `locales/` its translations.
`shared` and `app` have no slices, only segments.

## Rules (enforced by `npm run lint:arch`)

1. A layer imports only from layers below it. `features` may use `entities` and `shared`, never `pages`.
2. Slices of the same layer never import each other (`features/auth` ↛ `features/edit-profile`).
   Need to share? Move the shared piece down one layer.
3. Import another slice only through its public API: `@/entities/user` ✅ · `@/entities/user/ui/Avatar` ❌.
   Inside `shared`, import a segment's `index.ts` (`@/shared/lib`), not its files.
4. Inside a slice use relative imports; across slices use the `@/` alias (= `src/`).
5. `app` may dynamically import `mocks/browser.ts`; test files may use `src/test/*`.

The rules live in [../eslint.config.js](../eslint.config.js). If the lint fails, the layering is wrong — fix the code,
don't loosen the rules. (ESLint is used *only* for this; general linting is oxlint.)

## Where things live now

| Thing | Location |
|---|---|
| Fetch client, CSRF, `ApiError`, generated types | `shared/api` |
| Form controls, `ErrorBoundary` | `shared/ui` |
| Cookie reader, validation rules, `useDebounced`, `useInfiniteScrollSentinel` | `shared/lib` |
| i18n core (`initI18n`, `mergeLocales`, `setLanguage`, `LANGUAGES`) | `shared/i18n` |
| Session (`AuthProvider`, `useAuth`), user API, `Avatar` | `entities/user` |
| Movie API, infinite-list query hooks, `MovieCard` | `entities/movie` |
| Login/register/forgot/reset forms, OAuth buttons, logout, `safeRedirect` | `features/auth` |
| Search box + sort/filter bar, URL-synced filter state | `features/movie-search` |
| Profile form + picture upload | `features/edit-profile` |
| Language switcher (persists to the account) | `features/change-language` |
| Route table (lazy pages) + `RequireAuth` / `GuestOnly` | `app/router` |

## Adding a feature

1. `features/<name>/{ui,model,api,locales}/` + `index.ts` exporting only what pages need (and `locales`).
2. Register its `locales` in `app/i18n.ts`.
3. Compose it in a page under `pages/<route>/` and add a lazy route in `app/router/AppRouter.tsx`.
4. Add tests next to the code; run `npm run check`.

## Internationalisation

Every slice owns its strings: `locales/en.json` + `locales/fr.json`, exported as `locales`. `app/i18n.ts` merges them;
`mergeLocales` throws if two slices use the same top-level namespace, and a test asserts en/fr have identical keys.
Shared strings (`common`, `validation`, `errors`, `placeholder`) live in `shared/i18n/locales`. English is the default.

## Code splitting

Each page is a `React.lazy` chunk. The mock server is dev-only (`import.meta.env.DEV`) and is removed from production builds.
