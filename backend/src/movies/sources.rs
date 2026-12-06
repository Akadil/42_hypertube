//! External legal torrent sources. Each source is a trait implementation
//! so tests can plug in a mock and the rest of the code never touches the
//! network directly.

use std::{collections::HashSet, time::Duration};

use async_trait::async_trait;

const SOURCE_HTTP_TIMEOUT: Duration = Duration::from_secs(10);

/// One raw result from a source, before enrichment.
#[derive(Debug, Clone)]
pub struct RawMovie {
    pub name: String,
    /// A .torrent URL or a magnet: link.
    pub torrent_url: String,
    pub size_bytes: Option<i64>,
    pub seeders: Option<i32>,
    /// Name of the source that produced this result.
    pub source: &'static str,
}

#[async_trait]
pub trait TorrentSource: Send + Sync {
    fn name(&self) -> &'static str;
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<RawMovie>, String>;
    async fn popular(&self, limit: usize) -> Result<Vec<RawMovie>, String>;
}

/// Internet Archive (archive.org): royalty free and public domain movies.
/// Uses the JSON advancedsearch and metadata APIs.
pub struct ArchiveOrg {
    client: reqwest::Client,
}

impl ArchiveOrg {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(SOURCE_HTTP_TIMEOUT)
                .user_agent("hypertube/0.1")
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    /// Finds the .torrent file of an item, if the item has one.
    async fn torrent_url_for(&self, identifier: &str) -> Option<String> {
        let mut meta_url = reqwest::Url::parse("https://archive.org/metadata/").ok()?;
        meta_url.path_segments_mut().ok()?.push(identifier);
        let metadata: serde_json::Value = self
            .client
            .get(meta_url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let files = metadata["files"].as_array()?;
        for file in files {
            if let Some(name) = file["name"].as_str() {
                if name.ends_with(".torrent") {
                    let mut dl_url = reqwest::Url::parse("https://archive.org/download/").ok()?;
                    {
                        let mut segments = dl_url.path_segments_mut().ok()?;
                        segments.push(identifier);
                        for part in name.split('/') {
                            segments.push(part);
                        }
                    }
                    return Some(dl_url.to_string());
                }
            }
        }
        None
    }

    async fn search_docs(
        &self,
        q: &str,
        sort: &str,
        limit: usize,
    ) -> Result<Vec<RawMovie>, String> {
        let rows = limit.to_string();
        let url = reqwest::Url::parse_with_params(
            "https://archive.org/advancedsearch.php",
            &[
                ("q", q),
                ("fl[]", "identifier"),
                ("fl[]", "title"),
                ("rows", rows.as_str()),
                ("page", "1"),
                ("sort[]", sort),
                ("output", "json"),
            ],
        )
        .map_err(|err| err.to_string())?;
        let resp: serde_json::Value = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|err| err.to_string())?
            .error_for_status()
            .map_err(|err| err.to_string())?
            .json()
            .await
            .map_err(|err| err.to_string())?;
        let docs = resp["response"]["docs"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for doc in docs.into_iter().take(limit) {
            let identifier = doc["identifier"].as_str().ok_or("doc without identifier")?;
            let title = doc["title"].as_str().unwrap_or(identifier);
            if let Some(torrent_url) = self.torrent_url_for(identifier).await {
                out.push(RawMovie {
                    name: title.to_string(),
                    torrent_url,
                    size_bytes: None,
                    seeders: None,
                    source: "archive.org",
                });
            }
        }
        Ok(out)
    }
}

impl Default for ArchiveOrg {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TorrentSource for ArchiveOrg {
    fn name(&self) -> &'static str {
        "archive.org"
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<RawMovie>, String> {
        let q = format!("({query}) AND mediatype:movies");
        self.search_docs(&q, "title asc", limit).await
    }

    async fn popular(&self, limit: usize) -> Result<Vec<RawMovie>, String> {
        self.search_docs("mediatype:movies", "downloads desc", limit)
            .await
    }
}

/// linuxtracker.org: a legal torrent tracker for open source content.
/// Torrent pages are plain HTML: anchor tags of the form
/// /torrents/{infohash}/ link to a detail page whose download URL serves
/// the .torrent file. Best effort: failures surface as Err and the other
/// sources still answer.
pub struct LinuxTracker {
    client: reqwest::Client,
}

impl LinuxTracker {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(SOURCE_HTTP_TIMEOUT)
                .user_agent("hypertube/0.1")
                .build()
                .unwrap_or_else(|_| reqwest::Client::new()),
        }
    }

    async fn fetch_list(&self, url: reqwest::Url, limit: usize) -> Result<Vec<RawMovie>, String> {
        let html = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|err| err.to_string())?
            .error_for_status()
            .map_err(|err| err.to_string())?
            .text()
            .await
            .map_err(|err| err.to_string())?;
        Ok(scrape_linuxtracker_links(&html, limit))
    }
}

impl Default for LinuxTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TorrentSource for LinuxTracker {
    fn name(&self) -> &'static str {
        "linuxtracker.org"
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<RawMovie>, String> {
        let url = reqwest::Url::parse_with_params(
            "https://linuxtracker.org/torrents/",
            &[("search", query)],
        )
        .map_err(|err| err.to_string())?;
        self.fetch_list(url, limit).await
    }

    async fn popular(&self, limit: usize) -> Result<Vec<RawMovie>, String> {
        let url = reqwest::Url::parse("https://linuxtracker.org/torrents/")
            .map_err(|err| err.to_string())?;
        self.fetch_list(url, limit).await
    }
}

/// Extracts unique (name, infohash) pairs from /torrents/{40 hex}/ anchor tags.
fn scrape_linuxtracker_links(html: &str, limit: usize) -> Vec<RawMovie> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut rest = html;
    while let Some(href_pos) = rest.find("href=\"/torrents/") {
        let after = &rest[href_pos + 6..];
        let Some(end) = after.find('"') else { break };
        let path = &after[..end];
        let after_url = &after[end + 1..];
        // Advance past the closing `>` of the opening `<a>` tag so trailing
        // attributes (such as `class="..."`) do not leak into the title.
        let Some(tag_end) = after_url.find('>') else {
            break;
        };
        let inner = &after_url[tag_end + 1..];
        let Some(close) = inner.find("</a>") else {
            break;
        };
        let name = strip_tags(&inner[..close]);
        rest = &inner[close + 4..];
        let Some(hash) = path
            .strip_prefix("/torrents/")
            .and_then(|p| p.strip_suffix('/'))
        else {
            continue;
        };
        if hash.len() == 40
            && hash.chars().all(|c| c.is_ascii_hexdigit())
            && !name.is_empty()
            && seen.insert(hash.to_ascii_lowercase())
        {
            out.push(RawMovie {
                name,
                torrent_url: format!("https://linuxtracker.org/torrents/{hash}/download/"),
                size_bytes: None,
                seeders: None,
                source: "linuxtracker.org",
            });
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for char in html.chars() {
        match char {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(char),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrapes_linuxtracker_links() {
        let html = r#"<a href="/torrents/17bf3847a68dd10a3a94537f7c4619d53863589a/">Debian 12 netinst</a>
                      <a href="/about/">not a torrent</a>
                      <a href="/torrents/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/" class="title" title="tip"><b>Bold</b> Release</a>
                      <a href="/torrents/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA/">Duplicate Hash</a>"#;
        let found = scrape_linuxtracker_links(html, 10);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "Debian 12 netinst");
        assert_eq!(
            found[0].torrent_url,
            "https://linuxtracker.org/torrents/17bf3847a68dd10a3a94537f7c4619d53863589a/download/"
        );
        assert_eq!(found[1].name, "Bold Release");
    }

    #[test]
    fn respects_limit() {
        let html = r#"<a href="/torrents/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/">A</a>
                      <a href="/torrents/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/">B</a>
                      <a href="/torrents/cccccccccccccccccccccccccccccccccccccccc/">C</a>"#;
        assert_eq!(scrape_linuxtracker_links(html, 2).len(), 2);
    }
}
