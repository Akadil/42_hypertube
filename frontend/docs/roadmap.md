# Roadmap

## Done (verified by `npm run check`, 95 tests)
Auth (login, register, forgot/reset, OAuth buttons, session, guards) · language switcher saved to the account · library
(search, sort, filters in the URL, infinite scroll, watched badges) · own profile (edit + validated picture upload) · public
profile (no email) · error boundary · en/fr · FSD + architecture lint · tests · mock mode · Docker + nginx with strict CSP ·
OpenAPI spec with cookie/CSRF auth.

Placeholder: `pages/movie` (just the id + "Coming soon").
**Nothing is committed yet**, and nothing has been exercised in a real browser.

## Next: the video page (`/movies/:id`)
Proposed design (building it was approved; the open decisions below are not settled):
- **Details** from `GET /movies/{id}`: cover, summary, cast grouped by role, year, length, rating, genres; 404 → not found.
- **Player:** poll `GET /movies/{id}/status` (~2 s) until `ready_to_stream`, showing progress/peers; then
  `<video src="/api/movies/{id}/stream">` (cookie-authenticated, range requests; `503` + `Retry-After` = keep waiting).
  In mock mode the player is a **placeholder box** (the user's decision); status, subtitles and watched still work.
- **Subtitles:** `<track src="/api/movies/{id}/subtitles/{lang}">` (WebVTT) for English and the user's language; preselect the
  user's language, else English.
- **Watched:** `PUT /movies/{id}/watched` on first `play`, then invalidate the movies list so the badge updates.
- **Comments:** newest first, form (required, ≤ 2000 chars, shown as plain text — never HTML), author links to `/users/:id`,
  edit/delete on own comments only.
- **Slices:** `entities/comment`; `features/post-comment` (+ edit/delete); `features/play-movie` (player, status, subtitles,
  mark-watched); movie details UI in `entities/movie`; `pages/movie` composes them. Add mock handlers (already present for
  comments/status/subtitles/watched) and tests.

## Open decisions
1. Add `user_id` to the `Comment` schema in `openapi.yaml` (needed to link the author's profile) → then `npm run gen:api`.
2. When does a movie count as "watched": first play (proposed) vs after N minutes vs at the end.
3. Edit/delete of own comments in the UI (proposed: yes).

## After that
1. Verify in a real browser (`npm run dev:mock`): **console must be clean** (eliminatory), small screens, CSP, then
   `docker build` and inspect headers.
2. Close test gaps ([testing.md](testing.md)); accessibility pass.
3. Backend (not started; stack undecided — ask the user). See [backend-expectations.md](backend-expectations.md).
