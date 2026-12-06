//! Metadata enrichment (OMDb / TMDb). Providers are behind a trait so the
//! movie pipeline works without any API key, and tests can mock it.

use async_trait::async_trait;

use crate::{config::Config, movies::dto::CastMember};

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

/// Picks the configured provider: TMDb first, then OMDb.
pub fn provider_from_config(config: &Config) -> Option<Box<dyn MetadataProvider>> {
    if let Some(key) = &config.tmdb_api_key {
        return Some(Box::new(TmdbProvider {
            client: reqwest::Client::new(),
            api_key: key.clone(),
        }));
    }
    if let Some(key) = &config.omdb_api_key {
        return Some(Box::new(OmdbProvider {
            client: reqwest::Client::new(),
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
        let mut search_url = format!(
            "https://api.themoviedb.org/3/search/movie?api_key={}&query={}",
            self.api_key,
            url_encode(name)
        );
        if let Some(year) = year {
            search_url.push_str(&format!("&year={year}"));
        }
        let search: serde_json::Value = self
            .client
            .get(&search_url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let tmdb_id = search["results"][0]["id"].as_i64()?;

        let detail: serde_json::Value = self
            .client
            .get(format!(
                "https://api.themoviedb.org/3/movie/{tmdb_id}?api_key={}&append_to_response=credits",
                self.api_key
            ))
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
                .map(|path| format!("https://image.tmdb.org/t/p/w500{path}")),
            length_min: detail["runtime"].as_i64().map(|r| r as i32),
            summary: detail["overview"].as_str().map(str::to_string),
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
        let mut url = format!(
            "https://www.omdbapi.org/?apikey={}&t={}&plot=short",
            self.api_key,
            url_encode(name)
        );
        if let Some(year) = year {
            url.push_str(&format!("&y={year}"));
        }
        let resp: serde_json::Value = self
            .client
            .get(&url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        if resp["Response"].as_str() != Some("True") {
            return None;
        }
        let genres = resp["Genre"]
            .as_str()
            .map(|genres| {
                genres
                    .split(", ")
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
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
            rating: resp["imdbRating"]
                .as_str()
                .and_then(|r| r.parse().ok()),
            cover_url: match resp["Poster"].as_str() {
                Some(poster) if poster != "N/A" => Some(poster.to_string()),
                _ => None,
            },
            length_min: resp["Runtime"]
                .as_str()
                .and_then(|runtime| runtime.split(' ').next())
                .and_then(|minutes| minutes.parse().ok()),
            summary: match resp["Plot"].as_str() {
                Some(plot) if plot != "N/A" => Some(plot.to_string()),
                _ => None,
            },
            genres,
            cast,
        })
    }
}

fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
