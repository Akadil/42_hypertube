use serde::{Deserialize, Serialize};

use crate::movies::model::{Movie, MovieWithWatched};

/// One library entry, matching the `MovieSummary` schema.
#[derive(Debug, Serialize)]
pub struct MovieSummary {
    pub id: String,
    pub name: String,
    pub year: Option<i32>,
    pub rating: Option<f32>,
    pub cover_url: Option<String>,
    /// Only present when the caller is authenticated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watched: Option<bool>,
}

impl MovieSummary {
    pub fn from_row(row: &MovieWithWatched, authenticated: bool) -> Self {
        Self {
            id: row.movie.id.clone(),
            name: row.movie.name.clone(),
            year: row.movie.year,
            rating: row.movie.rating,
            cover_url: row.movie.cover_url.clone(),
            watched: authenticated.then_some(row.watched),
        }
    }
}

/// A page of results, matching the `MoviePage` schema.
#[derive(Debug, Serialize)]
pub struct MoviePage {
    pub items: Vec<MovieSummary>,
    pub page: u32,
    pub limit: u32,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CastMember {
    pub name: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct SubtitleInfo {
    pub lang: String,
    pub url: String,
}

/// Full movie details, matching the `Movie` schema.
#[derive(Debug, Serialize)]
pub struct MovieDetail {
    pub id: String,
    pub name: String,
    pub rating: Option<f32>,
    pub year: Option<i32>,
    pub length: Option<i32>,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub cast: Vec<CastMember>,
    pub cover_url: Option<String>,
    pub subtitles: Vec<SubtitleInfo>,
    pub comments_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watched: Option<bool>,
}

impl MovieDetail {
    pub fn from_movie(movie: &Movie, comments_count: i64, watched: Option<bool>) -> Self {
        let cast = serde_json::from_value(movie.cast.clone()).unwrap_or_default();
        Self {
            id: movie.id.clone(),
            name: movie.name.clone(),
            rating: movie.rating,
            year: movie.year,
            length: movie.length_min,
            summary: movie.summary.clone(),
            genres: movie.genres.clone(),
            cast,
            cover_url: movie.cover_url.clone(),
            subtitles: movie
                .subtitle_langs
                .iter()
                .map(|lang| SubtitleInfo {
                    lang: lang.clone(),
                    url: format!("/movies/{}/subtitles/{lang}", movie.id),
                })
                .collect(),
            comments_count,
            watched,
        }
    }
}

/// Allowed sort criteria for GET /movies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Popularity,
    Rating,
    Year,
    Genre,
}

impl Sort {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "name" => Some(Sort::Name),
            "popularity" => Some(Sort::Popularity),
            "rating" => Some(Sort::Rating),
            "year" => Some(Sort::Year),
            "genre" => Some(Sort::Genre),
            _ => None,
        }
    }

    /// Whitelisted SQL fragment, safe to interpolate into ORDER BY.
    pub fn sql(&self) -> &'static str {
        match self {
            Sort::Name => "lower(m.name)",
            Sort::Popularity => "m.popularity",
            Sort::Rating => "m.rating",
            Sort::Year => "m.year",
            Sort::Genre => "m.genres[1]",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Asc,
    Desc,
}

impl Order {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "asc" => Some(Order::Asc),
            "desc" => Some(Order::Desc),
            _ => None,
        }
    }

    pub fn sql(&self) -> &'static str {
        match self {
            Order::Asc => "ASC",
            Order::Desc => "DESC",
        }
    }
}

/// Query parameters of GET /movies.
#[derive(Debug, Deserialize)]
pub struct MovieQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    pub query: Option<String>,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub genre: Option<String>,
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    pub rating_min: Option<f32>,
    pub rating_max: Option<f32>,
}

fn default_page() -> u32 {
    1
}

fn default_limit() -> u32 {
    20
}

pub const MAX_QUERY_LEN: usize = 200;
pub const MAX_LIMIT: u32 = 100;
pub const MIN_YEAR: i32 = 1888;

impl MovieQuery {
    pub fn offset(&self) -> i64 {
        (self.page.max(1) - 1) as i64 * self.limit as i64
    }

    /// Trimmed search query, or `None` when empty or blank.
    pub fn trimmed_query(&self) -> Option<&str> {
        self.query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
    }

    /// True when any search, sort or filter parameter is present. Those require auth.
    pub fn is_search(&self) -> bool {
        self.trimmed_query().is_some()
            || self.sort.is_some()
            || self.order.is_some()
            || self.genre.as_deref().is_some_and(|g| !g.trim().is_empty())
            || self.year_from.is_some()
            || self.year_to.is_some()
            || self.rating_min.is_some()
            || self.rating_max.is_some()
    }
}
