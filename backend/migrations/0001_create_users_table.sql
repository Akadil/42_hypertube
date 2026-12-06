-- Users of the platform. password_hash stays NULL for accounts that only
-- authenticate through OAuth.
CREATE TABLE IF NOT EXISTS users (
    id                  BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    email               TEXT NOT NULL UNIQUE,
    username            TEXT NOT NULL UNIQUE,
    password_hash       TEXT,
    first_name          TEXT NOT NULL,
    last_name           TEXT NOT NULL,
    language            TEXT NOT NULL DEFAULT 'en',
    profile_picture_url TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
