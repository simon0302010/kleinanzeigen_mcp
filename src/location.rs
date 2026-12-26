use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const SUGGESTIONS_URL: &str = "https://www.kleinanzeigen.de/s-ort-empfehlungen.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedLocation {
    pub id: String,
    pub name: String,
}

pub async fn resolve_location(
    query: &str,
    client: &reqwest::Client,
) -> anyhow::Result<ResolvedLocation> {
    let suggestions: Map<String, Value> = client
        .get(SUGGESTIONS_URL)
        .query(&[("query", query)])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    pick_location(query, &suggestions)
        .ok_or_else(|| anyhow::anyhow!("No location found for query: {query}"))
}

/// Prefers an exact name match, otherwise the site's first (best) suggestion.
/// `_0` is the catch-all entry for the whole country.
fn pick_location(query: &str, suggestions: &Map<String, Value>) -> Option<ResolvedLocation> {
    let query = query.to_lowercase();
    let mut candidates = suggestions
        .iter()
        .filter(|(key, _)| *key != "_0")
        .filter_map(|(key, name)| {
            Some(ResolvedLocation {
                id: key.trim_start_matches('_').to_string(),
                name: name.as_str()?.to_string(),
            })
        });
    let first = candidates.next()?;
    if first.name.to_lowercase() == query {
        return Some(first);
    }
    candidates
        .find(|c| c.name.to_lowercase() == query)
        .or(Some(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(query: &str, json: &str) -> Option<String> {
        pick_location(query, &serde_json::from_str(json).unwrap()).map(|l| l.id)
    }

    #[test]
    fn test_prefers_exact_match() {
        let json = r#"{"_0":"Deutschland","_1":"Mitte - Berlin","_3331":"Berlin"}"#;
        assert_eq!(pick("berlin", json).as_deref(), Some("3331"));
    }

    #[test]
    fn test_falls_back_to_first_suggestion_in_site_order() {
        let json = r#"{"_0":"Deutschland","_6411":"München - Bayern","_16370":"Ramersdorf - München"}"#;
        assert_eq!(pick("München", json).as_deref(), Some("6411"));
    }

    #[test]
    fn test_no_match() {
        assert_eq!(pick("x", "{}"), None);
        assert_eq!(pick("x", r#"{"_0":"Deutschland"}"#), None);
    }
}
