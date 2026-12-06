//! External legal torrent sources. Each source is a trait implementation
//! so tests can plug in a mock and the rest of the code never touches the
//! network directly.

use async_trait::async_trait;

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
            client: reqwest::Client::new(),
        }
    }

    /// Finds the .torrent file of an item, if the item has one.
    async fn torrent_url_for(&self, identifier: &str) -> Option<String> {
        let url = format!("https://archive.org/metadata/{identifier}");
        let metadata: serde_json::Value = self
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
        let files = metadata["files"].as_array()?;
        for file in files {
            if let Some(name) = file["name"].as_str() {
                if name.ends_with(".torrent") {
                    return Some(format!("https://archive.org/download/{identifier}/{name}"));
                }
            }
        }
        None
    }

    async fn search_docs(&self, q: &str, sort: &str, limit: usize) -> Result<Vec<RawMovie>, String> {
        let url = format!(
            "https://archive.org/advancedsearch.php?q={}&fl[]=identifier&fl[]=title&rows={limit}&page=1&sort[]={}&output=json",
            url_encode(q),
            url_encode(sort)
        );
        let resp: serde_json::Value = self
            .client
            .get(&url)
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

/// legittorrents.info: another legal source. Pages are plain HTML, so the
/// scraper only extracts anchor tags that link to .torrent files. Best
/// effort: failures surface as Err and the other sources still answer.
pub struct LegitTorrents {
    client: reqwest::Client,
}

impl LegitTorrents {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    async fn fetch_list(&self, url: &str, limit: usize) -> Result<Vec<RawMovie>, String> {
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
        Ok(scrape_torrent_links(&html, limit))
    }
}

impl Default for LegitTorrents {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TorrentSource for LegitTorrents {
    fn name(&self) -> &'static str {
        "legittorrents.info"
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<RawMovie>, String> {
        self.fetch_list(
            &format!("https://legittorrents.info/index.php?search={}", url_encode(query)),
            limit,
        )
        .await
    }

    async fn popular(&self, limit: usize) -> Result<Vec<RawMovie>, String> {
        self.fetch_list("https://legittorrents.info/top100.php", limit)
            .await
    }
}

/// Extracts (name, torrent url) pairs from anchor tags pointing at
/// .torrent files.
fn scrape_torrent_links(html: &str, limit: usize) -> Vec<RawMovie> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(href_pos) = rest.find("href=\"") {
        let after = &rest[href_pos + 6..];
        let Some(end) = after.find('"') else { break };
        let url = &after[..end];
        let after_url = &after[end + 1..];
        let Some(close) = after_url.find("</a>") else { break };
        let text = &after_url[..close];
        let name = strip_tags(text);
        if url.ends_with(".torrent") && !name.is_empty() {
            let torrent_url = if url.starts_with("http") {
                url.to_string()
            } else {
                format!("https://legittorrents.info{url}")
            };
            out.push(RawMovie {
                name,
                torrent_url,
                size_bytes: None,
                seeders: None,
                source: "legittorrents.info",
            });
            if out.len() >= limit {
                break;
            }
        }
        rest = &after_url[close + 4..];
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrapes_anchor_links() {
        let html = r#"<a href="/torrents/123/some-movie.torrent">Some Movie</a>
                      <a href="/page/other">not a torrent</a>
                      <a href="https://x.example/f.torrent"><b>Bold</b> Name</a>"#;
        let found = scrape_torrent_links(html, 10);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "Some Movie");
        assert_eq!(
            found[0].torrent_url,
            "https://legittorrents.info/torrents/123/some-movie.torrent"
        );
        assert_eq!(found[1].name, "Bold Name");
    }

    #[test]
    fn respects_limit() {
        let html = r#"<a href="/a.torrent">A</a><a href="/b.torrent">B</a><a href="/c.torrent">C</a>"#;
        assert_eq!(scrape_torrent_links(html, 2).len(), 2);
    }
}
