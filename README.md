# Kleinanzeigen MCP Server

An MCP (Model Context Protocol) server in Rust that lets AI agents search
[Kleinanzeigen.de](https://www.kleinanzeigen.de) — Germany's largest
classifieds marketplace — and retrieve individual listing details.

## Tools

### `search_listings`
Search Kleinanzeigen and return result summaries as structured JSON.

**Parameters:**
- `query` (optional) — search keyword(s)
- `category` (optional) — numeric category ID, e.g. `217` for bicycles (the number after `c` in a Kleinanzeigen category URL)
- `min_price` / `max_price` (optional) — price range in EUR
- `location` (optional) — place name or German postal code
- `radius_km` (optional) — search radius (0/5/10/20/30/50/100/150/200 km)
- `sort_by` (optional) — `newest` (default), `price_low_to_high`, `price_high_to_low`, `closest`
- `page` (optional, default 1)
- `max_results` (optional, default 50, max 500)

### `get_listing`
Get full details for one listing by ID or URL.

## Build & Run

```bash
# Build
cargo build --release

# Run via MCP client
cargo run --release
```

## MCP Client Configuration

For Claude Desktop or any MCP client, add to your config:

```json
{
  "mcpServers": {
    "kleinanzeigen": {
      "command": "/path/to/kleinanzeigen-mcp/target/release/kleinanzeigen-mcp"
    }
  }
}
```

## Architecture

```
src/
├── main.rs                    # MCP server wiring (rmcp stdio transport)
├── location.rs                # Place-name → location ID resolution
├── kleinanzeigen/
│   ├── mod.rs
│   ├── models.rs              # Data types (ListingSummary, FullListing, etc.)
│   ├── url_builder.rs         # Search and listing URL construction
│   ├── parser.rs              # Page → structured data parsing
│   └── client.rs              # HTTP client with cookie store, delay, error handling
└── mcp/
    └── mod.rs                 # Tool definitions
```

## Technical Notes

- Uses `rmcp` (official Rust MCP SDK) with stdio transport.
- Single `reqwest::Client` with cookie store, gzip/brotli, and 30s timeout.
- 1.5s delay between paginated requests.
- Searches go through the site's own search form endpoint, which builds the
  canonical results URL.
- Search results are read from the JSON embedded in the results page. If that
  data is missing, the tool returns an error instead of an empty list.
- Location resolution via Kleinanzeigen's suggestion API.
- All tool outputs are structured JSON (not pre-formatted text).
- Logging goes to stderr (stdout is the MCP transport channel).

## Legal Notice

This software interacts with Kleinanzeigen.de, whose terms of service
restrict automated scraping. **Use responsibly:**

- Keep request rates low (built-in delays between paginated requests).
- Do not use for mass data extraction or commercial re-purposing.
- This tool is intended for personal/integration use cases (e.g., an AI
  assistant searching for products on behalf of a user).
- The authors are not affiliated with Kleinanzeigen.

You are responsible for complying with Kleinanzeigen's ToS and applicable
laws (including German data protection law) when using this software.
