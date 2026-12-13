# Hypertube — Backend

Server side of Hypertube: authentication, user profiles, movie search across external sources, BitTorrent download + on-the-fly streaming, comments, and the RESTful API (OAuth2).

> Stack is free (any language / framework / web server). **Forbidden:** any library that builds a video stream from a torrent (`webtorrent`, `pulsar`, `peerflix`, …). The torrent client / streaming logic must be our own.

## Responsibilities

### 1. Users & authentication
- Register with: email, username, last name, first name, password (**hashed + salted**, never plain text).
- Login with username/password.
- **Omniauth / OAuth login**: at least 2 strategies — **42** + one of our choice.
- Password reset via emailed link (single-use, expiring token).
- Logout from any page (invalidate session/token).
- Profile: edit email, profile picture, info, preferred language (default `en`).
- Public profile of any user (picture + info) — **email stays private** except for the owner.

### 2. Library / search
- Query **at least two external legal sources** (e.g. archive.org, legittorrents.info) — video content only, royalty-free / legally distributable.
- Enrich results with OMDb / TMDb: name, year, IMDb rating, cover image, genre, summary, cast (producer, director, main cast), length.
- No search → return most popular videos (sort by downloads / seeders / peers…).
- Search → results sorted by name.
- Sorting & filtering: name, genre, rating, year, …
- **Pagination** (server-side) for the frontend's infinite scroll.
- Per-user **watched / unwatched** state.
- Authenticated users only.

### 3. Video part
- Movie details endpoint (all collected info).
- Comments on a movie: post + list.
- **Torrent streaming**:
  - Start the torrent download on the server if the file isn't already stored.
  - Begin streaming once enough data is buffered; everything runs **in the background, non-blocking**.
  - Download + stream simultaneously (not "after download completes").
  - Fully downloaded movies are kept on disk to avoid re-download.
  - **Cleanup job**: delete movies not watched for **1 month**.
- **Subtitles**: fetch English subtitles if available; also fetch subtitles in the user's preferred language when it differs from the video's language. Serve them (e.g. WebVTT) for the player.
- **Transcoding**: if the file isn't browser-native (not mp4/webm), convert on the fly (at minimum **mkv** support, e.g. via ffmpeg).
- Support HTTP range requests for seeking.

### 4. RESTful API (OAuth2)
Authenticated users only, except the front page.

| Method | Route | Description |
|---|---|---|
| POST | `/oauth/token` | Takes client + secret, returns an auth token |
| GET | `/users` | List of users (`id`, `username`) |
| GET | `/users/:id` | `username`, profile picture URL. **No email** unless requester is the owner |
| PATCH | `/users/:id` | Update `username`, `email`, `password`, profile picture URL. Own profile only → otherwise **403** |
| GET | `/movies` | Front-page movies (`id`, `name`) — public |
| GET | `/movies/:id` | name, id, IMDb mark, year, length, available subtitles, number of comments |
| GET | `/comments` | Latest comments (author username, date, content, id) |
| GET | `/comments/:id` | comment, author username, id, date |
| PATCH | `/comments/:id` | Edit (`comment`, `username`) |
| DELETE | `/comments/:id` | Delete a comment |
| POST | `/comments` or `/movies/:movie_id/comments` | Body: `comment`, `movie_id`; the rest is filled by the server |

- Any other route/method must **not** be usable → return the proper HTTP code (404 / 405 / 401 / 403…).
- Must be genuinely RESTful (proper verbs, status codes, stateless, resource URLs) — we'll have to prove it at defense.

## Security (eliminatory — any breach = 0)
- Passwords hashed (bcrypt/argon2), never stored in clear.
- Protection against **SQL injection** (parameterized queries / ORM).
- Protection against **XSS / HTML & JS injection** (validate + escape user content, comments included).
- **Validate every form and every upload** (type, size, content of profile pictures); no unwanted content.
- Authorization checks on every protected route (ownership on PATCH/DELETE).
- Secrets (credentials, API keys, OAuth client secrets, env vars) live **only** in a local `.env` that is **git-ignored**. Committing them = automatic failure. Provide a `.env.example` with placeholders.
- No errors, warnings or notices from the server.

## Suggested layout
```
backend/
├── README.md
├── .env.example        # placeholders only — real .env is git-ignored
├── src/
│   ├── auth/           # local login, OAuth (42 + other), password reset
│   ├── users/
│   ├── movies/         # search, external sources, OMDb/TMDb enrichment
│   ├── comments/
│   ├── streaming/      # torrent engine, range requests, transcoding, subtitles
│   ├── jobs/           # cleanup of movies unwatched > 1 month
│   └── api/            # OAuth2 token + REST routes
└── tests/
```

## Environment variables (`.env`, not committed)
Examples: DB connection, session/JWT secret, 42 OAuth client id/secret, second provider id/secret, OAuth2 API client credentials, SMTP settings, OMDb/TMDb API key, storage path for downloaded movies.

## Legal
Only use sources providing royalty-free or legally distributable content (archive.org, legittorrents.info, …). Never download or stream copyrighted material without rights.

## Checklist
- [ ] Register / login / logout / reset password
- [ ] OAuth: 42 + one more
- [ ] Profile edit + public profile (email private)
- [ ] Search over ≥ 2 external sources, sort/filter/paginate
- [ ] OMDb/TMDb enrichment
- [ ] Watched state per user
- [ ] Torrent download + simultaneous streaming (own implementation)
- [ ] Persist finished downloads; purge after 1 month unwatched
- [ ] Subtitles (English + preferred language)
- [ ] On-the-fly conversion (mkv at minimum)
- [ ] Comments
- [ ] REST API + OAuth2, correct HTTP codes, unknown routes rejected
- [ ] Security review (hashing, SQLi, XSS, uploads, secrets)

## Run locally

Prerequisites: a Rust toolchain, Postgres, and ffmpeg (only needed for on the fly transcoding and subtitle extraction).

    cp .env.example .env    # then fill in the real values; .env is git-ignored
    docker compose up -d db # or use any local Postgres
    cargo run               # serves on http://127.0.0.1:3000 (PORT/HOST in .env)

Run the tests (they create throwaway databases, so DATABASE_URL must point
at a Postgres the user can create databases on):

    DATABASE_URL=postgres://postgres@127.0.0.1:5432/hypertube cargo test

## Code layout

    src/main.rs, src/server.rs   boot: config, tracing, pool, migrations, serve
    src/app.rs                   router, middleware layers, 404 fallback
    src/error.rs                 ApiError -> {code, message} JSON responses
    src/extract.rs               JSON, query, path and multipart extractors mapped to ApiError
    src/auth/                    register/login/logout, reset, OAuth 42 + GitHub, sessions, JWT
    src/users/                   profiles, picture upload, REST routes
    src/movies/                  external sources, OMDb/TMDb enrichment, search, watched
    src/comments/                comments with output sanitization
    src/streaming/               torrent engine: bencode, wire protocol, tracker, disk, pieces
    src/api/                     POST /oauth/token (client credentials)

The REST contract is openapi.yaml at the repo root. All SQL goes through
sqlx with bound parameters. Passwords are Argon2id hashes. User content is
sanitized on output (ammonia). Secrets live only in the git-ignored .env.
