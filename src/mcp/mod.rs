use schemars::JsonSchema;

#[derive(Debug, serde::Deserialize, JsonSchema)]
pub struct SearchListingsParams {
    #[schemars(description = "Search keyword(s) — e.g. \"Rennrad\", \"Sofa\"")]
    pub query: Option<String>,
    #[schemars(description = "Numeric category ID, e.g. \"217\" for bicycles. Omit for all categories.")]
    pub category: Option<String>,
    #[schemars(description = "Minimum price in EUR")]
    pub min_price: Option<u64>,
    #[schemars(description = "Maximum price in EUR")]
    pub max_price: Option<u64>,
    #[schemars(description = "Place name or German postal code — e.g. \"Berlin\", \"80331\"")]
    pub location: Option<String>,
    #[schemars(description = "Search radius in km (0/5/10/20/30/50/100/150/200). Requires location.")]
    pub radius_km: Option<u32>,
    #[schemars(description = "Sort order: newest, price_low_to_high, price_high_to_low, closest")]
    pub sort_by: Option<String>,
    #[schemars(description = "Starting page (default 1)")]
    pub page: Option<u32>,
    #[schemars(description = "Maximum results to collect (default 50, max 500)")]
    pub max_results: Option<u32>,
}

#[derive(Debug, serde::Deserialize, JsonSchema)]
pub struct GetListingParams {
    #[schemars(description = "Listing ID (numeric) or full listing URL from Kleinanzeigen")]
    pub listing_id: String,
}
