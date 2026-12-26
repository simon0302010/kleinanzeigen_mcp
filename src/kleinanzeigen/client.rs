use super::models::*;
use super::parser;
use super::url_builder::SearchUrlBuilder;
use crate::location::resolve_location;
use std::collections::HashSet;
use std::time::Duration;

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const PAGE_DELAY: Duration = Duration::from_millis(1500);
const MAX_RESULTS_CAP: u32 = 500;

#[derive(Clone)]
pub struct KleinanzeigenClient {
    client: reqwest::Client,
}

impl KleinanzeigenClient {
    pub fn new() -> anyhow::Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(REQUEST_TIMEOUT)
            .cookie_store(true)
            .gzip(true)
            .brotli(true)
            .build()?;
        Ok(Self { client })
    }

    pub async fn search(&self, params: SearchParams) -> Result<SearchResult, SearchError> {
        let max_results = params.max_results.min(MAX_RESULTS_CAP);
        let mut all_listings = Vec::new();
        let mut seen_ids = HashSet::new();
        let first_page = params.page.max(1);
        let mut current_page = first_page;
        let mut total_results = None;
        let mut has_next;

        let resolved_location = if let Some(ref loc) = params.location {
            let trimmed = loc.trim();
            if !trimmed.is_empty() {
                Some(
                    resolve_location(trimmed, &self.client)
                        .await
                        .map_err(|e| SearchError::LocationResolution(e.to_string()))?,
                )
            } else {
                None
            }
        } else {
            None
        };

        if params.sort_by == SortOrder::Closest && resolved_location.is_none() {
            return Err(SearchError::Validation(
                "sort_by=closest requires a location parameter".into(),
            ));
        }
        if params.radius_km.is_some_and(|r| r > 0) && resolved_location.is_none() {
            return Err(SearchError::Validation(
                "radius_km requires a location parameter".into(),
            ));
        }

        loop {
            let page_params = SearchParams {
                page: current_page,
                ..params.clone()
            };

            let url = SearchUrlBuilder::build_search_url(&page_params, resolved_location.as_ref())
                .map_err(SearchError::Validation)?;
            let response = self.fetch_page(&url).await?;
            let html = response.text().await.map_err(|e| SearchError::Http(e.to_string()))?;

            let result = parser::parse_search_results(&html, current_page)
                .map_err(SearchError::Parse)?;

            if total_results.is_none() {
                total_results = result.total_results;
            }
            has_next = result.has_next_page;

            let remaining = max_results.saturating_sub(all_listings.len() as u32) as usize;
            let count_before = all_listings.len();
            // Promoted listings repeat across pages.
            all_listings.extend(
                result
                    .listings
                    .into_iter()
                    .filter(|l| seen_ids.insert(l.id.clone()))
                    .take(remaining),
            );

            let found_new = all_listings.len() > count_before;
            if all_listings.len() as u32 >= max_results || !has_next || !found_new {
                break;
            }

            current_page += 1;
            tokio::time::sleep(PAGE_DELAY).await;
        }

        Ok(SearchResult {
            listings: all_listings,
            total_results,
            page: first_page,
            has_next_page: has_next,
        })
    }

    pub async fn get_listing(&self, listing_id: &str) -> Result<FullListing, SearchError> {
        let url = SearchUrlBuilder::build_listing_url(listing_id).map_err(SearchError::Validation)?;
        let response = self.fetch_page(&url).await?;

        let html = response.text().await.map_err(|e| SearchError::Http(e.to_string()))?;

        parser::parse_listing_detail(&html)
            .ok_or_else(|| SearchError::NotFound(listing_id.to_string()))
    }

    async fn fetch_page(&self, url: &url::Url) -> Result<reqwest::Response, SearchError> {
        let response = self
            .client
            .get(url.as_str())
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    SearchError::Timeout(url.to_string())
                } else {
                    SearchError::Http(e.to_string())
                }
            })?;

        let status = response.status();
        if status == reqwest::StatusCode::FORBIDDEN {
            return Err(SearchError::Blocked(
                "403 Forbidden — Kleinanzeigen blocked this request".into(),
            ));
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(SearchError::Blocked(
                "429 Too Many Requests — rate limited".into(),
            ));
        }
        if matches!(status, reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::GONE) {
            return Err(SearchError::NotFound(url.to_string()));
        }
        if !status.is_success() {
            return Err(SearchError::Http(format!("HTTP {status}")));
        }

        Ok(response)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SearchError {
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("Timeout fetching {0}")]
    Timeout(String),
    #[error("Blocked: {0}")]
    Blocked(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Parse error: {0}")]
    Parse(String),
    #[error("Location resolution error: {0}")]
    LocationResolution(String),
    #[error("Validation error: {0}")]
    Validation(String),
}
