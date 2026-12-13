-- Movies discovered from external legal torrent sources. The id is the
-- torrent infohash in lowercase hex, which also deduplicates sources.
CREATE TABLE IF NOT EXISTS movies (
    id             TEXT PRIMARY KEY,
    name           TEXT NOT NULL,
    year           INTEGER,
    rating         REAL,
    cover_url      TEXT,
    length_min     INTEGER,
    summary        TEXT,
    genres         TEXT[] NOT NULL DEFAULT '{}',
    cast_members           JSONB NOT NULL DEFAULT '[]',
    torrent_url    TEXT NOT NULL,
    source         TEXT NOT NULL,
    size_bytes     BIGINT,
    seeders        INTEGER,
    popularity     INTEGER NOT NULL DEFAULT 0,
    subtitle_langs TEXT[] NOT NULL DEFAULT '{}',
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS movies_name_idx ON movies (name);

-- Per user watched state. watched_at feeds the 1 month cleanup job.
CREATE TABLE IF NOT EXISTS watched (
    user_id    BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    movie_id   TEXT NOT NULL REFERENCES movies (id) ON DELETE CASCADE,
    watched_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, movie_id)
);
