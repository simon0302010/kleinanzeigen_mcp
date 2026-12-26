use super::models::SearchParams;
use crate::location::ResolvedLocation;
use url::Url;

const BASE_URL: &str = "https://www.kleinanzeigen.de";

pub struct SearchUrlBuilder;

impl SearchUrlBuilder {
    /// Builds a URL for the site's own search form endpoint, which redirects to
    /// the canonical results page.
    ///
    /// The canonical path format is order-sensitive, and the site silently drops
    /// filters it cannot parse, so let the server construct it.
    pub fn build_search_url(
        params: &SearchParams,
        location: Option<&ResolvedLocation>,
    ) -> Result<Url, String> {
        let category = params
            .category
            .as_deref()
            .map(parse_category)
            .transpose()?
            .flatten();

        let mut url =
            Url::parse(&format!("{BASE_URL}/s-suchanfrage.html")).expect("valid search URL");
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("keywords", params.query.as_deref().unwrap_or("").trim());
            query.append_pair("sortingField", params.sort_by.as_str());
            if let Some(id) = category {
                query.append_pair("categoryId", id);
            }
            if let Some(loc) = location {
                query.append_pair("locationId", &loc.id);
                if let Some(radius) = params.radius_km {
                    query.append_pair("radius", &radius.to_string());
                }
            }
            if let Some(min) = params.min_price {
                query.append_pair("minPrice", &min.to_string());
            }
            if let Some(max) = params.max_price {
                query.append_pair("maxPrice", &max.to_string());
            }
            if params.page > 1 {
                query.append_pair("pageNum", &params.page.to_string());
            }
        }
        Ok(url)
    }

    /// Accepts a bare listing ID, a listing path or a full listing URL.
    pub fn build_listing_url(listing: &str) -> Result<Url, String> {
        let id = extract_listing_id(listing)
            .ok_or_else(|| format!("not a listing ID or listing URL: {listing}"))?;
        Ok(Url::parse(&format!("{BASE_URL}/s-anzeige/{id}")).expect("valid listing URL"))
    }
}

/// Listing URLs look like `/s-anzeige/<slug>/<id>-<category>-<location>`.
fn extract_listing_id(listing: &str) -> Option<&str> {
    let path = listing.trim().split(['?', '#']).next()?;
    let last = path.trim_end_matches('/').rsplit('/').next()?;
    let id = last.split('-').next()?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// Accepts `217`, `c217` or `k0c217`; an empty string, `0` and `k0` mean "all categories".
fn parse_category(category: &str) -> Result<Option<&str>, String> {
    let trimmed = category.trim();
    let id = trimmed.strip_prefix("k0").unwrap_or(trimmed);
    let id = id.strip_prefix('c').unwrap_or(id);
    if id.is_empty() || id == "0" {
        Ok(None)
    } else if id.bytes().all(|b| b.is_ascii_digit()) {
        Ok(Some(id))
    } else {
        Err(format!(
            "category must be a numeric ID such as \"217\", got \"{category}\""
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kleinanzeigen::models::SortOrder;
    use std::collections::HashMap;

    fn query_of(params: &SearchParams, loc: Option<&ResolvedLocation>) -> HashMap<String, String> {
        let url = SearchUrlBuilder::build_search_url(params, loc).unwrap();
        assert_eq!(url.path(), "/s-suchanfrage.html");
        url.query_pairs().into_owned().collect()
    }

    fn berlin() -> ResolvedLocation {
        ResolvedLocation {
            id: "3331".into(),
            name: "Berlin".into(),
        }
    }

    #[test]
    fn test_keyword_only() {
        let q = query_of(
            &SearchParams {
                query: Some(" Kühlschrank grün ".into()),
                ..Default::default()
            },
            None,
        );
        assert_eq!(q["keywords"], "Kühlschrank grün");
        assert_eq!(q["sortingField"], "SORTING_DATE");
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn test_all_filters() {
        let q = query_of(
            &SearchParams {
                query: Some("rennrad".into()),
                category: Some("c217".into()),
                min_price: Some(100),
                max_price: Some(300),
                radius_km: Some(10),
                sort_by: SortOrder::PriceLowToHigh,
                page: 2,
                ..Default::default()
            },
            Some(&berlin()),
        );
        assert_eq!(q["categoryId"], "217");
        assert_eq!(q["locationId"], "3331");
        assert_eq!(q["radius"], "10");
        assert_eq!(q["minPrice"], "100");
        assert_eq!(q["maxPrice"], "300");
        assert_eq!(q["sortingField"], "PRICE_AMOUNT");
        assert_eq!(q["pageNum"], "2");
    }

    #[test]
    fn test_parse_category() {
        assert_eq!(parse_category("217"), Ok(Some("217")));
        assert_eq!(parse_category("k0c217"), Ok(Some("217")));
        assert_eq!(parse_category("k0"), Ok(None));
        assert_eq!(parse_category(""), Ok(None));
        assert!(parse_category("Fahrräder").is_err());
    }

    #[test]
    fn test_listing_url() {
        let expected = "https://www.kleinanzeigen.de/s-anzeige/1234567890";
        for input in [
            "1234567890",
            " 1234567890 ",
            "/s-anzeige/red-bike/1234567890-217-3331",
            "https://www.kleinanzeigen.de/s-anzeige/red-bike-28/1234567890-217-3331?utm=x",
        ] {
            let url = SearchUrlBuilder::build_listing_url(input).unwrap();
            assert_eq!(url.as_str(), expected, "input: {input}");
        }
        assert!(SearchUrlBuilder::build_listing_url("red-bike").is_err());
        assert!(SearchUrlBuilder::build_listing_url("").is_err());
    }
}
