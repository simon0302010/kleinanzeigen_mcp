mod kleinanzeigen;
mod location;
mod mcp;

use kleinanzeigen::client::KleinanzeigenClient;
use rmcp::{
    handler::server::wrapper::Parameters,
    ErrorData as McpError, ServerHandler, ServiceExt, tool, tool_handler, tool_router,
    transport::io::stdio,
};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    client: KleinanzeigenClient,
}

#[tool_router]
impl AppState {
    #[tool(description = "Search Kleinanzeigen.de for classified listings. Returns structured JSON with results. Max 500 results per call.")]
    async fn search_listings(
        &self,
        params: Parameters<mcp::SearchListingsParams>,
    ) -> Result<rmcp::model::CallToolResult, McpError> {
        let p = params.0;
        let sort_by = match p.sort_by.as_deref().unwrap_or("newest") {
            "price_low_to_high" => kleinanzeigen::models::SortOrder::PriceLowToHigh,
            "price_high_to_low" => kleinanzeigen::models::SortOrder::PriceHighToLow,
            "closest" => kleinanzeigen::models::SortOrder::Closest,
            "newest" => kleinanzeigen::models::SortOrder::Newest,
            other => {
                return Ok(rmcp::model::CallToolResult::structured_error(serde_json::json!({
                    "error": format!("Validation error: unknown sort_by \"{other}\"; use newest, price_low_to_high, price_high_to_low or closest")
                })));
            }
        };

        let search_params = kleinanzeigen::models::SearchParams {
            query: p.query,
            category: p.category,
            min_price: p.min_price,
            max_price: p.max_price,
            location: p.location,
            radius_km: p.radius_km,
            sort_by,
            page: p.page.unwrap_or(1),
            max_results: p.max_results.unwrap_or(50).min(500),
        };

        match self.client.search(search_params).await {
            Ok(result) => {
                let value = serde_json::to_value(result).unwrap_or(serde_json::Value::Null);
                Ok(rmcp::model::CallToolResult::structured(value))
            }
            Err(e) => {
                let error_value = serde_json::json!({"error": e.to_string()});
                Ok(rmcp::model::CallToolResult::structured_error(error_value))
            }
        }
    }

    #[tool(description = "Get full details for a single Kleinanzeigen listing by ID or URL. Returns structured JSON.")]
    async fn get_listing(
        &self,
        params: Parameters<mcp::GetListingParams>,
    ) -> Result<rmcp::model::CallToolResult, McpError> {
        match self.client.get_listing(&params.0.listing_id).await {
            Ok(listing) => {
                let value = serde_json::to_value(listing).unwrap_or(serde_json::Value::Null);
                Ok(rmcp::model::CallToolResult::structured(value))
            }
            Err(kleinanzeigen::client::SearchError::NotFound(id)) => {
                let error_value = serde_json::json!({"error": "Listing not found", "listing_id": id});
                Ok(rmcp::model::CallToolResult::structured_error(error_value))
            }
            Err(e) => {
                let error_value = serde_json::json!({"error": e.to_string()});
                Ok(rmcp::model::CallToolResult::structured_error(error_value))
            }
        }
    }
}

#[tool_handler(name = "kleinanzeigen-mcp", version = "0.1.0", instructions = "MCP server for searching Kleinanzeigen.de — Germany's largest classifieds marketplace. Use search_listings to find ads, get_listing for full details.")]
impl ServerHandler for AppState {}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    tracing::info!("Starting Kleinanzeigen MCP server");

    let state = AppState {
        client: KleinanzeigenClient::new()?,
    };

    let service = state.serve(stdio()).await?;
    tracing::info!("Server ready");
    service.waiting().await?;

    Ok(())
}
