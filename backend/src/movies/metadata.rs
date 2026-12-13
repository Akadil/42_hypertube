//! Metadata enrichment (OMDb / TMDb). Providers are behind a trait so the
//! movie pipeline works without any API key, and tests can mock it.

use std::time::Duration;

use async_trait::async_trait;

use crate::{config::Config, movies::dto::CastMember};

const METADATA_HTTP_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Default)]
pub struct MovieMetadata {
    pub year: Option<i32>,
    pub rating: Option<f32>,
    pub cover_url: Option<String>,
    pub length_min: Option<i32>,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub cast: Vec<CastMember>,
}

#[async_trait]
pub trait MetadataProvider: Send + Sync {
    fn name(&self) -> &'static str;
    async fn enrich(&self, name: &str, year: Option<i32>) -> Option<MovieMetadata>;
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(METADATA_HTTP_TIMEOUT)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Picks the configured provider: TMDb first, then OMDb.
pub fn provider_from_config(config: &Config) -> Option<Box<dyn MetadataProvider>> {
    if let Some(key) = &config.tmdb_api_key {
        return Some(Box::new(TmdbProvider {
            client: http_client(),
            api_key: key.clone(),
        }));
    }
    if let Some(key) = &config.omdb_api_key {
        return Some(Box::new(OmdbProvider {
            client: http_client(),
            api_key: key.clone(),
        }));
    }
    None
}

/// TMDb (themoviedb.org) provider.
pub struct TmdbProvider {
    client: reqwest::Client,
    api_key: String,
}

#[async_trait]
impl MetadataProvider for TmdbProvider {
    fn name(&self) -> &'static str {
        "tmdb"
    }

    async fn enrich(&self, name: &str, year: Option<i32>) -> Option<MovieMetadata> {
        let mut params = vec![("api_key", self.api_key.as_str()), ("query", name)];
        let year_str = year.map(|y| y.to_string());
        if let Some(y) = year_str.as_deref() {
            params.push(("year", y));
        }
        let search_url =
            reqwest::Url::parse_with_params("https://api.themoviedb.org/3/search/movie", &params)
                .ok()?;
        let search: serde_json::Value = self
            .client
            .get(search_url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let tmdb_id = search["results"][0]["id"].as_i64()?;

        let detail_url = reqwest::Url::parse_with_params(
            &format!("https://api.themoviedb.org/3/movie/{tmdb_id}"),
            &[
                ("api_key", self.api_key.as_str()),
                ("append_to_response", "credits"),
            ],
        )
        .ok()?;
        let detail: serde_json::Value = self
            .client
            .get(detail_url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;

        let genres = detail["genres"]
            .as_array()
            .map(|genres| {
                genres
                    .iter()
                    .filter_map(|genre| genre["name"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let mut cast: Vec<CastMember> = Vec::new();
        if let Some(crew) = detail["credits"]["crew"].as_array() {
            for member in crew {
                let job = member["job"].as_str().unwrap_or("");
                if job == "Director" || job == "Producer" {
                    if let Some(name) = member["name"].as_str() {
                        cast.push(CastMember {
                            name: name.to_string(),
                            role: job.to_lowercase(),
                        });
                    }
                }
            }
        }
        if let Some(actors) = detail["credits"]["cast"].as_array() {
            for actor in actors.iter().take(5) {
                if let Some(name) = actor["name"].as_str() {
                    cast.push(CastMember {
                        name: name.to_string(),
                        role: "actor".to_string(),
                    });
                }
            }
        }
        Some(MovieMetadata {
            year: detail["release_date"]
                .as_str()
                .and_then(|date| date.get(..4))
                .and_then(|y| y.parse().ok()),
            rating: detail["vote_average"].as_f64().map(|r| r as f32),
            cover_url: detail["poster_path"]
                .as_str()
                .filter(|path| !path.is_empty())
                .map(|path| format!("https://image.tmdb.org/t/p/w500{path}")),
            length_min: detail["runtime"]
                .as_i64()
                .filter(|&r| r > 0)
                .map(|r| r as i32),
            summary: detail["overview"]
                .as_str()
                .filter(|text| !text.is_empty())
                .map(str::to_string),
            genres,
            cast,
        })
    }
}

/// OMDb (omdbapi.com) provider.
pub struct OmdbProvider {
    client: reqwest::Client,
    api_key: String,
}

#[async_trait]
impl MetadataProvider for OmdbProvider {
    fn name(&self) -> &'static str {
        "omdb"
    }

    async fn enrich(&self, name: &str, year: Option<i32>) -> Option<MovieMetadata> {
        let mut params = vec![
            ("apikey", self.api_key.as_str()),
            ("t", name),
            ("plot", "short"),
        ];
        let year_str = year.map(|y| y.to_string());
        if let Some(y) = year_str.as_deref() {
            params.push(("y", y));
        }
        let url = reqwest::Url::parse_with_params("https://www.omdbapi.com/", &params).ok()?;
        let resp: serde_json::Value = self
            .client
            .get(url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        parse_omdb_response(&resp)
    }
}

fn parse_omdb_response(resp: &serde_json::Value) -> Option<MovieMetadata> {
    if resp["Response"].as_str() != Some("True") {
        return None;
    }
    let genres = match resp["Genre"].as_str() {
        Some(raw) if raw != "N/A" => raw
            .split(',')
            .map(str::trim)
            .filter(|g| !g.is_empty() && *g != "N/A")
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    let mut cast: Vec<CastMember> = Vec::new();
    if let Some(director) = resp["Director"].as_str() {
        if director != "N/A" {
            cast.push(CastMember {
                name: director.to_string(),
                role: "director".to_string(),
            });
        }
    }
    if let Some(actors) = resp["Actors"].as_str() {
        if actors != "N/A" {
            for actor in actors.split(", ").take(5) {
                cast.push(CastMember {
                    name: actor.to_string(),
                    role: "actor".to_string(),
                });
            }
        }
    }
    Some(MovieMetadata {
        year: resp["Year"]
            .as_str()
            .and_then(|y| y.get(..4))
            .and_then(|y| y.parse().ok()),
        rating: resp["imdbRating"].as_str().and_then(|r| r.parse().ok()),
        cover_url: match resp["Poster"].as_str() {
            Some(poster) if poster != "N/A" && !poster.is_empty() => Some(poster.to_string()),
            _ => None,
        },
        length_min: resp["Runtime"]
            .as_str()
            .and_then(|runtime| runtime.split(' ').next())
            .and_then(|minutes| minutes.parse().ok()),
        summary: match resp["Plot"].as_str() {
            Some(plot) if plot != "N/A" && !plot.is_empty() => Some(plot.to_string()),
            _ => None,
        },
        genres,
        cast,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omdb_filters_na_genres() {
        let resp = serde_json::json!({
            "Response": "True",
            "Year": "1968",
            "Genre": "N/A",
            "Director": "N/A",
            "Actors": "N/A",
            "Poster": "N/A",
            "Plot": "N/A",
            "imdbRating": "N/A",
            "Runtime": "N/A"
        });
        let meta = parse_omdb_response(&resp).unwrap();
        assert_eq!(meta.year, Some(1968));
        assert!(meta.genres.is_empty());
        assert!(meta.cast.is_empty());
        assert!(meta.cover_url.is_none());
        assert!(meta.summary.is_none());
    }
}
