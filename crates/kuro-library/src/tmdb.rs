use crate::error::Result;
use crate::parser::{MediaKind, ParsedMedia};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tracing::warn;
use url::Url;

const DEFAULT_TMDB_BASE_URL: &str = "https://api.themoviedb.org/3";
const DEFAULT_TMDB_IMAGE_BASE: &str = "https://image.tmdb.org/t/p";

/// Enriched TMDB metadata (localized in `zh-CN` by default).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TmdbMetadata {
    pub tmdb_id: u64,
    pub title: String,
    pub original_title: Option<String>,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub rating: Option<f64>,
    pub release_date: Option<String>,
    pub media_type: String,
}

/// TMDB `zh-CN` metadata and poster scraper with graceful offline fallback.
#[derive(Debug, Clone)]
pub struct TmdbClient {
    api_key: Option<String>,
    language: String,
    base_url: String,
    image_base_url: String,
    http: reqwest::Client,
}

impl Default for TmdbClient {
    fn default() -> Self {
        Self::new(None)
    }
}

impl TmdbClient {
    pub fn new(api_key: Option<String>) -> Self {
        let cleaned = api_key
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let http = reqwest::Client::builder()
            .user_agent("KuroPlay/0.1 (kuro-library)")
            .timeout(Duration::from_secs(15))
            .build()
            .expect("failed to build TMDB reqwest client");
        Self {
            api_key: cleaned,
            language: "zh-CN".to_string(),
            base_url: DEFAULT_TMDB_BASE_URL.to_string(),
            image_base_url: DEFAULT_TMDB_IMAGE_BASE.to_string(),
            http,
        }
    }

    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = language.into();
        self
    }

    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into().trim_end_matches('/').to_string();
        self
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    /// Scrape TMDB metadata for a parsed media item.
    ///
    /// Gracefully returns `Ok(None)` without any network I/O when no API key is configured.
    pub async fn scrape_media(&self, parsed: &ParsedMedia) -> Result<Option<TmdbMetadata>> {
        let Some(ref key) = self.api_key else {
            return Ok(None);
        };
        if parsed.title.trim().is_empty() {
            return Ok(None);
        }

        let primary_type = match parsed.kind {
            MediaKind::Series | MediaKind::Anime => "tv",
            MediaKind::Movie | MediaKind::Unknown => "movie",
        };

        if let Some(hit) = self
            .search_endpoint(key, primary_type, &parsed.title, parsed.year)
            .await?
        {
            return Ok(Some(hit));
        }

        // Fallback to the opposite media type if initial search returned no hit
        let fallback_type = if primary_type == "tv" { "movie" } else { "tv" };
        self.search_endpoint(key, fallback_type, &parsed.title, parsed.year)
            .await
    }

    /// Best-effort TMDB scrape that logs network/API warnings and falls back to `None` offline.
    pub async fn scrape_media_best_effort(&self, parsed: &ParsedMedia) -> Option<TmdbMetadata> {
        match self.scrape_media(parsed).await {
            Ok(meta) => meta,
            Err(err) => {
                warn!(title = %parsed.title, error = %err, "TMDB scrape failed; using offline fallback");
                None
            }
        }
    }

    async fn search_endpoint(
        &self,
        key: &str,
        media_type: &str,
        query: &str,
        year: Option<u16>,
    ) -> Result<Option<TmdbMetadata>> {
        let mut url = Url::parse(&format!("{}/search/{}", self.base_url, media_type))?;
        let is_v4_bearer = key.starts_with("eyJ") && key.len() > 40;

        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("query", query);
            pairs.append_pair("language", &self.language);
            pairs.append_pair("include_adult", "false");
            if let Some(y) = year {
                let year_param = if media_type == "tv" {
                    "first_air_date_year"
                } else {
                    "year"
                };
                pairs.append_pair(year_param, &y.to_string());
            }
            if !is_v4_bearer {
                pairs.append_pair("api_key", key);
            }
        }

        let mut req = self.http.get(url);
        if is_v4_bearer {
            req = req.bearer_auth(key);
        }

        let resp = req.send().await?.error_for_status()?;
        let body = resp.text().await?;
        parse_tmdb_search_response(&body, media_type, &self.image_base_url)
    }
}

/// Parse a TMDB `/search/movie` or `/search/tv` JSON response into `TmdbMetadata`.
pub fn parse_tmdb_search_response(
    json: &str,
    media_type: &str,
    image_base_url: &str,
) -> Result<Option<TmdbMetadata>> {
    #[derive(Deserialize)]
    struct TmdbResult {
        id: u64,
        title: Option<String>,
        name: Option<String>,
        original_title: Option<String>,
        original_name: Option<String>,
        overview: Option<String>,
        poster_path: Option<String>,
        backdrop_path: Option<String>,
        vote_average: Option<f64>,
        release_date: Option<String>,
        first_air_date: Option<String>,
    }

    #[derive(Deserialize)]
    struct TmdbSearchResponse {
        #[serde(default)]
        results: Vec<TmdbResult>,
    }

    let parsed: TmdbSearchResponse = serde_json::from_str(json)?;
    let Some(first) = parsed.results.into_iter().next() else {
        return Ok(None);
    };

    let img_base = image_base_url.trim_end_matches('/');
    let poster_url = first
        .poster_path
        .filter(|p| !p.is_empty())
        .map(|p| format!("{img_base}/w500{p}"));
    let backdrop_url = first
        .backdrop_path
        .filter(|p| !p.is_empty())
        .map(|p| format!("{img_base}/w1280{p}"));

    let title = first
        .title
        .or(first.name)
        .unwrap_or_else(|| format!("TMDB #{}", first.id));
    let original_title = first.original_title.or(first.original_name);
    let overview = first.overview.filter(|s| !s.trim().is_empty());
    let release_date = first.release_date.or(first.first_air_date);

    Ok(Some(TmdbMetadata {
        tmdb_id: first.id,
        title,
        original_title,
        overview,
        poster_url,
        backdrop_url,
        rating: first.vote_average,
        release_date,
        media_type: media_type.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_media_filename;

    #[tokio::test]
    async fn offline_fallback_when_no_api_key() {
        let client = TmdbClient::new(None);
        assert!(!client.is_configured());
        let parsed = parse_media_filename("Dune.Part.Two.2024.2160p.DV.Remux.mkv");
        let meta = client.scrape_media(&parsed).await.unwrap();
        assert!(meta.is_none());
    }

    #[test]
    fn parses_tmdb_zh_cn_movie_response() {
        let json = r#"{
            "page": 1,
            "results": [
                {
                    "id": 693134,
                    "title": "沙丘2",
                    "original_title": "Dune: Part Two",
                    "overview": "保罗·厄崔迪与契妮和弗雷曼人联手，踏上复仇之路。",
                    "poster_path": "/dune2.jpg",
                    "backdrop_path": "/dune2_bg.jpg",
                    "vote_average": 8.3,
                    "release_date": "2024-02-27"
                }
            ]
        }"#;

        let meta = parse_tmdb_search_response(json, "movie", DEFAULT_TMDB_IMAGE_BASE)
            .unwrap()
            .unwrap();
        assert_eq!(meta.tmdb_id, 693134);
        assert_eq!(meta.title, "沙丘2");
        assert_eq!(meta.original_title.as_deref(), Some("Dune: Part Two"));
        assert_eq!(
            meta.poster_url.as_deref(),
            Some("https://image.tmdb.org/t/p/w500/dune2.jpg")
        );
        assert_eq!(
            meta.backdrop_url.as_deref(),
            Some("https://image.tmdb.org/t/p/w1280/dune2_bg.jpg")
        );
        assert_eq!(meta.rating, Some(8.3));
    }
}
