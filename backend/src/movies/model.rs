use sqlx::FromRow;

/// A row of the `movies` table. `id` is the torrent infohash in hex.
#[derive(Debug, Clone, FromRow)]
pub struct Movie {
    pub id: String,
    pub name: String,
    pub year: Option<i32>,
    pub rating: Option<f32>,
    pub cover_url: Option<String>,
    pub length_min: Option<i32>,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    #[sqlx(rename = "cast_members")]
    pub cast: serde_json::Value,
    pub torrent_url: String,
    pub source: String,
    pub size_bytes: Option<i64>,
    pub seeders: Option<i32>,
    pub popularity: i32,
    pub subtitle_langs: Vec<String>,
}

/// A movie joined with the requester's watched flag.
#[derive(Debug, FromRow)]
pub struct MovieWithWatched {
    #[sqlx(flatten)]
    pub movie: Movie,
    pub watched: bool,
}
