use super::models::*;
use scraper::{ElementRef, Html, Node, Selector};
use serde_json::Value;

const BASE_URL: &str = "https://www.kleinanzeigen.de";

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid CSS selector")
}

/// Parses a results page. `page` is the page number that was requested.
///
/// Result data comes from the JSON the page embeds for its own frontend, which
/// is richer than the visible markup. Returns an error, not an empty
/// list, if that data is missing from a page that should have results.
pub fn parse_search_results(html: &str, page: u32) -> Result<SearchResult, String> {
    let total_results = extract_tracking_number(html, "onsite_search_total_results");
    let actual_page = extract_tracking_number(html, "onsite_search_results_page_number");

    let empty = SearchResult {
        listings: Vec::new(),
        total_results,
        page,
        has_next_page: false,
    };
    // Past the last page, the site may serve a different page than requested.
    if total_results == Some(0) || actual_page.is_some_and(|p| p != u64::from(page)) {
        return Ok(empty);
    }

    let document = Html::parse_document(html);
    let ads = extract_result_ads(&document)
        .ok_or("no result data found; the Kleinanzeigen page layout may have changed")?;
    let listings: Vec<ListingSummary> = ads
        .iter()
        .filter_map(|ad| parse_ad(&ad["organicAdPreview"]))
        .collect();
    if listings.is_empty() && total_results.is_some() {
        return Err("results exist but none could be read; the Kleinanzeigen page layout may have changed".into());
    }

    Ok(SearchResult {
        listings,
        has_next_page: has_link_to_page(&document, page + 1),
        ..empty
    })
}

fn extract_result_ads(document: &Html) -> Option<Vec<Value>> {
    document
        .select(&selector("astro-island[props*='resultAds']"))
        .filter_map(|el| serde_json::from_str::<Value>(el.value().attr("props")?).ok())
        .find_map(|props| match decode_astro(props.get("resultAds")?) {
            Value::Array(ads) => Some(ads),
            _ => None,
        })
}

/// Decodes Astro's prop serialization, where every value is a `[type, value]`
/// pair: type 0 is a plain value or object, type 1 is an array.
fn decode_astro(encoded: &Value) -> Value {
    let Some(pair) = encoded.as_array() else {
        return Value::Null;
    };
    match (pair.first().and_then(Value::as_u64), pair.get(1)) {
        (Some(1), Some(Value::Array(items))) => items.iter().map(decode_astro).collect(),
        (_, Some(Value::Object(map))) => map
            .iter()
            .map(|(k, v)| (k.clone(), decode_astro(v)))
            .collect(),
        (_, Some(value)) => value.clone(),
        _ => Value::Null,
    }
}

fn parse_ad(ad: &Value) -> Option<ListingSummary> {
    let text = |key: &str| {
        ad[key]
            .as_str()
            .map(|s| decode_entities(s).trim().to_string())
            .filter(|s| !s.is_empty())
    };

    let location = [text("locationName"), text("parentLocationName")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let image = &ad["imageList"][0];

    Some(ListingSummary {
        id: ad["id"].as_u64()?.to_string(),
        title: text("title")?,
        price: text("price").and_then(|t| parse_price_text(&t)),
        thumbnail_url: image["adTableThumbnailLargeUrl"]
            .as_str()
            .or_else(|| image["xLargeUrl"].as_str())
            .map(str::to_string),
        location: (!location.is_empty()).then_some(location),
        posted_date: text("sortingDate"),
        listing_url: format!("{BASE_URL}{}", ad["seoLink"].as_str()?),
        seller_type: match ad["posterType"].as_str() {
            Some("PRIVATE") => Some("private".into()),
            Some("COMMERCIAL") => Some("commercial".into()),
            _ => None,
        },
        description_snippet: text("description"),
    })
}

/// The site double-escapes some characters, leaving entities such as `&#x2F;`.
fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    Html::parse_fragment(&s.replace('<', "&lt;"))
        .root_element()
        .text()
        .collect()
}

fn has_link_to_page(document: &Html, page: u32) -> bool {
    let segment = format!("seite:{page}");
    document
        .select(&selector("a[href*='seite:'], [data-url*='seite:']"))
        .filter_map(|el| el.value().attr("href").or_else(|| el.value().attr("data-url")))
        .any(|link| {
            link.split('/')
                .any(|part| part.strip_prefix("s-").unwrap_or(part) == segment)
        })
}

/// Reads a number from the page's analytics data, e.g. `"key":"123"`.
fn extract_tracking_number(html: &str, key: &str) -> Option<u64> {
    let rest = html.split_once(&format!("\"{key}\":\""))?.1;
    rest.split_once('"')?.0.parse().ok()
}

/// Parses a listing page. Returns `None` if the page is not a listing, which
/// happens when the site redirects away from a listing that no longer exists.
pub fn parse_listing_detail(html: &str) -> Option<FullListing> {
    let document = Html::parse_document(html);
    let first_text = |css: &str| {
        document
            .select(&selector(css))
            .map(element_text)
            .find(|t| !t.is_empty())
    };

    let title = first_text("#viewad-title")?;
    let id = document
        .select(&selector("#viewad-ad-id-box li"))
        .map(element_text)
        .find(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))?;

    let mut images: Vec<String> = Vec::new();
    for img in document.select(&selector("#viewad-product .galleryimage-element img")) {
        let src = img.value().attr("data-imgsrc").or(img.value().attr("src"));
        if let Some(src) = src.filter(|s| s.starts_with("http"))
            && !images.iter().any(|i| i == src)
        {
            images.push(src.to_string());
        }
    }

    let breadcrumb = document
        .select(&selector("#vap-brdcrmb [itemprop='name']"))
        .map(element_text)
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" > ");

    Some(FullListing {
        id,
        title,
        description: first_text("#viewad-description-text"),
        price: first_text("#viewad-price").and_then(|t| parse_price_text(&t)),
        category_breadcrumb: (!breadcrumb.is_empty()).then_some(breadcrumb),
        attributes: extract_attributes(&document),
        features: document
            .select(&selector("#viewad-configuration .checktag"))
            .map(element_text)
            .collect(),
        images,
        location: first_text("#viewad-locality"),
        seller_name: first_text("#viewad-contact .userprofile-vip"),
        seller_type: extract_seller_type(html),
        posted_date: first_text("#viewad-extra-info > div:first-child > span"),
        shipping_info: first_text(".boxedarticle--details--shipping")
            .map(|s| s.trim_start_matches('+').trim().to_string()),
        status: if html.contains("adExpired:true") {
            ListingStatus::Deleted
        } else {
            ListingStatus::Active
        },
    })
}

/// Visible text with whitespace collapsed and `<br>` kept as a line break.
fn element_text(el: ElementRef) -> String {
    let mut raw = String::new();
    for node in el.descendants() {
        match node.value() {
            Node::Text(t) => raw.push_str(&t.replace(['\n', '\r'], " ")),
            Node::Element(e) if e.name() == "br" => raw.push('\n'),
            _ => {}
        }
    }
    raw.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn extract_attributes(document: &Html) -> Vec<Attribute> {
    let value_sel = selector(".addetailslist--detail--value");
    document
        .select(&selector("#viewad-details .addetailslist--detail"))
        .filter_map(|li| {
            let value = element_text(li.select(&value_sel).next()?);
            let label = element_text(li).strip_suffix(&value)?.trim().to_string();
            Some(Attribute { label, value })
        })
        .collect()
}

fn extract_seller_type(html: &str) -> Option<String> {
    let rest = html.split_once(r#""ad_seller_type":""#)?.1;
    match rest.split_once('"')?.0.to_lowercase().as_str() {
        "private" => Some("private".into()),
        "trade" | "commercial" => Some("commercial".into()),
        _ => None,
    }
}

fn parse_price_text(text: &str) -> Option<PriceInfo> {
    let cleaned = text.trim();
    let negotiable = cleaned.to_lowercase().contains("vb");

    let number: String = cleaned
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == ',')
        .collect();
    let amount = number.replace(',', ".").parse::<f64>().ok();

    Some(PriceInfo {
        amount,
        currency: "EUR".into(),
        negotiable,
        price_on_request: amount.is_none().then_some(true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn results_page(ads: Value, total: u32, page: u32, links: &str) -> String {
        let props = json!({ "resultAds": [1, ads] })
            .to_string()
            .replace('&', "&amp;")
            .replace('"', "&quot;");
        format!(
            r#"<html><script>x={{"onsite_search_results_page_number":"{page}","onsite_search_total_results":"{total}"}}</script>
            <body>{links}<astro-island props="{props}"></astro-island></body></html>"#
        )
    }

    fn sample_ads() -> Value {
        json!([[0, {
            "sponsoredAdPresent": [0, false],
            "organicAdPreview": [0, {
                "id": [0, 1234567890],
                "title": [0, "Red bike"],
                "description": [0, "Black &#x2F; red"],
                "seoLink": [0, "/s-anzeige/red-bike/1234567890-217-1"],
                "price": [0, "1.250 € VB"],
                "posterType": [0, "COMMERCIAL"],
                "sortingDate": [0, "Heute, 19:01"],
                "locationName": [0, "12345"],
                "parentLocationName": [0, "Sampletown"],
                "imageList": [1, [[0, {
                    "adTableThumbnailLargeUrl": [0, "https://img.example/1.jpg"]
                }]]]
            }]
        }]])
    }

    #[test]
    fn test_parse_search_results() {
        let links = r#"<a href="/s-seite:2/bike/k0">2</a>"#;
        let result =
            parse_search_results(&results_page(sample_ads(), 90930, 1, links), 1).unwrap();
        assert_eq!(result.total_results, Some(90930));
        assert!(result.has_next_page);
        let ad = &result.listings[0];
        assert_eq!(ad.id, "1234567890");
        assert_eq!(ad.title, "Red bike");
        assert_eq!(ad.description_snippet.as_deref(), Some("Black / red"));
        assert_eq!(ad.price.as_ref().unwrap().amount, Some(1250.0));
        assert_eq!(ad.location.as_deref(), Some("12345 Sampletown"));
        assert_eq!(ad.seller_type.as_deref(), Some("commercial"));
        assert_eq!(ad.posted_date.as_deref(), Some("Heute, 19:01"));
        assert_eq!(ad.thumbnail_url.as_deref(), Some("https://img.example/1.jpg"));
        assert_eq!(
            ad.listing_url,
            "https://www.kleinanzeigen.de/s-anzeige/red-bike/1234567890-217-1"
        );
    }

    #[test]
    fn test_next_page_matches_whole_number() {
        let links = r#"<a href="/s-bikes/seite:20/c217">20</a>"#;
        let result = parse_search_results(&results_page(sample_ads(), 50, 1, links), 1).unwrap();
        assert!(!result.has_next_page);
    }

    #[test]
    fn test_no_results() {
        let html = r#"<script>{"onsite_search_total_results":"0"}</script>"#;
        let result = parse_search_results(html, 1).unwrap();
        assert!(result.listings.is_empty());
        assert_eq!(result.total_results, Some(0));
    }

    #[test]
    fn test_page_past_the_end_is_empty() {
        let result = parse_search_results(&results_page(sample_ads(), 25, 1, ""), 9).unwrap();
        assert!(result.listings.is_empty());
        assert!(!result.has_next_page);
    }

    #[test]
    fn test_unknown_layout_is_an_error() {
        assert!(parse_search_results("<html><body></body></html>", 1).is_err());
        assert!(parse_search_results(&results_page(json!([]), 25, 1, ""), 1).is_err());
    }

    #[test]
    fn test_parse_listing_detail() {
        let html = r##"
            <script>{"ad_seller_type":"Private"} adExpired:false,</script>
            <div id="vap-brdcrmb"><a><span itemprop="name">Bikes</span></a><a><span itemprop="name">Road</span></a></div>
            <div id="viewad-product">
              <div class="galleryimage-element"><img src="https://img.example/1.jpg" data-imgsrc="https://img.example/1.jpg"></div>
              <div class="galleryimage-element"><img src="https://img.example/2.jpg"></div>
            </div>
            <h1 id="viewad-title" data-soldlabel="Nicht mehr verfügbar"> Red bike</h1>
            <h2 id="viewad-price"> 900 €</h2>
            <span class="boxedarticle--details--shipping"> + Versand ab 5,90 €</span>
            <span id="viewad-locality"> 12345 Sampletown</span>
            <div id="viewad-extra-info"><div><i></i><span>13.12.2026</span></div><div id="viewad-cntr"><span></span></div></div>
            <div id="viewad-details"><ul><li class="addetailslist--detail">
                Zustand<span class="addetailslist--detail--value"> Sehr Gut</span></li></ul></div>
            <div id="viewad-configuration"><li class="checktag">Lights</li></div>
            <p id="viewad-description-text"> Line one<br />Line
                two<br/><br/>No longer: nicht mehr verfügbar</p>
            <div id="viewad-contact"><span class="userprofile-vip"> <a>Sam</a></span></div>
            <div id="viewad-ad-id-box"><ul><li>Anzeigen-ID</li><li>1234567890</li></ul></div>
            <article data-adid="999">other ad</article>"##;
        let ad = parse_listing_detail(html).unwrap();
        assert_eq!(ad.id, "1234567890");
        assert_eq!(ad.title, "Red bike");
        assert_eq!(
            ad.description.as_deref(),
            Some("Line one\nLine two\n\nNo longer: nicht mehr verfügbar")
        );
        assert_eq!(ad.price.unwrap().amount, Some(900.0));
        assert_eq!(ad.category_breadcrumb.as_deref(), Some("Bikes > Road"));
        assert_eq!(ad.attributes[0].label, "Zustand");
        assert_eq!(ad.attributes[0].value, "Sehr Gut");
        assert_eq!(ad.features, ["Lights"]);
        assert_eq!(ad.images.len(), 2);
        assert_eq!(ad.location.as_deref(), Some("12345 Sampletown"));
        assert_eq!(ad.seller_name.as_deref(), Some("Sam"));
        assert_eq!(ad.seller_type.as_deref(), Some("private"));
        assert_eq!(ad.posted_date.as_deref(), Some("13.12.2026"));
        assert_eq!(ad.shipping_info.as_deref(), Some("Versand ab 5,90 €"));
        assert_eq!(ad.status, ListingStatus::Active);
    }

    #[test]
    fn test_non_listing_page_is_none() {
        assert!(parse_listing_detail("<html><body>Home</body></html>").is_none());
    }

    #[test]
    fn test_parse_price() {
        let price = |t| parse_price_text(t).unwrap();
        assert_eq!(price("120 € VB").amount, Some(120.0));
        assert!(price("120 € VB").negotiable);
        assert_eq!(price("1.699 €").amount, Some(1699.0));
        assert!(!price("1.699 €").negotiable);
        assert_eq!(price("VB").amount, None);
        assert!(price("VB").negotiable);
        assert_eq!(price("Zu verschenken").amount, None);
        assert_eq!(price("").price_on_request, Some(true));
    }
}
