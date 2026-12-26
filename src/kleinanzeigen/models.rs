use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceInfo {
    pub amount: Option<f64>,
    pub currency: String,
    pub negotiable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_on_request: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListingSummary {
    pub id: String,
    pub title: String,
    pub price: Option<PriceInfo>,
    pub thumbnail_url: Option<String>,
    pub location: Option<String>,
    pub posted_date: Option<String>,
    pub listing_url: String,
    pub seller_type: Option<String>,
    pub description_snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullListing {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub price: Option<PriceInfo>,
    pub category_breadcrumb: Option<String>,
    pub attributes: Vec<Attribute>,
    pub features: Vec<String>,
    pub images: Vec<String>,
    pub location: Option<String>,
    pub seller_name: Option<String>,
    pub seller_type: Option<String>,
    pub posted_date: Option<String>,
    pub shipping_info: Option<String>,
    pub status: ListingStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attribute {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ListingStatus {
    Active,
    Deleted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchParams {
    pub query: Option<String>,
    pub category: Option<String>,
    pub min_price: Option<u64>,
    pub max_price: Option<u64>,
    pub location: Option<String>,
    pub radius_km: Option<u32>,
    pub sort_by: SortOrder,
    pub page: u32,
    pub max_results: u32,
}

impl Default for SearchParams {
    fn default() -> Self {
        Self {
            query: None,
            category: None,
            min_price: None,
            max_price: None,
            location: None,
            radius_km: None,
            sort_by: SortOrder::Newest,
            page: 1,
            max_results: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SortOrder {
    Newest,
    PriceLowToHigh,
    PriceHighToLow,
    Closest,
}

impl SortOrder {
    pub fn as_str(&self) -> &'static str {
        match self {
            SortOrder::Newest => "SORTING_DATE",
            SortOrder::PriceLowToHigh => "PRICE_AMOUNT",
            SortOrder::PriceHighToLow => "PRICE_AMOUNT_DESC",
            SortOrder::Closest => "DISTANCE",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub listings: Vec<ListingSummary>,
    pub total_results: Option<u64>,
    pub page: u32,
    pub has_next_page: bool,
}


