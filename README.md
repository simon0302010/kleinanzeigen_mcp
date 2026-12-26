# kleinanzeigen-mcp

An MCP server that lets Claude (or any other MCP client) search [Kleinanzeigen](https://www.kleinanzeigen.de) and read listings. Written in Rust.

Ask for something like "find me a road bike under 300 € within 10 km of Berlin" and it does the searching for you.

## Setup

You need a recent Rust toolchain.

```bash
git clone https://github.com/simon0302010/kleinanzeigen_mcp
cd kleinanzeigen_mcp
cargo build --release
```

Then add it to your MCP client's config. For Claude Desktop:

```json
{
  "mcpServers": {
    "kleinanzeigen": {
      "command": "/path/to/kleinanzeigen_mcp/target/release/kleinanzeigen-mcp"
    }
  }
}
```

Or for Claude Code:

```bash
claude mcp add kleinanzeigen /path/to/kleinanzeigen_mcp/target/release/kleinanzeigen-mcp
```

## Tools

`search_listings` searches for ads. Everything is optional:

| Parameter | |
| --- | --- |
| `query` | what to search for |
| `category` | category ID, e.g. `217` for bicycles |
| `min_price`, `max_price` | in euros |
| `location` | city or postal code |
| `radius_km` | 5, 10, 20, 30, 50, 100, 150 or 200, needs a `location` |
| `sort_by` | `newest` (default), `price_low_to_high`, `price_high_to_low` or `closest` (needs a `location`) |
| `page` | page to start from |
| `max_results` | 50 by default, 500 at most |

To find a category ID, open the category on Kleinanzeigen and look at the end of the URL: `/s-fahrraeder/c217` is `217`.

`get_listing` takes a listing ID or URL and returns the whole ad: description, price, photos, seller, attributes and so on.

## When it breaks

There's no official API, so this reads the website. If Kleinanzeigen changes its pages, searches will fail with an error saying the layout may have changed. The code to fix is most likely in `src/kleinanzeigen/parser.rs`.

## Please don't hammer the site

Kleinanzeigen's terms restrict automated scraping. This is meant for personal searches, not for collecting data in bulk, and it waits 1.5 seconds between result pages. You're responsible for how you use it.

Not affiliated with Kleinanzeigen.
