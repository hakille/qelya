//! Universal Model Context Protocol (MCP) JSON-RPC 2.0 Hub & Generative UI Compiler
//! for Liquid Cards OS.
//!
//! Core thesis: *"MCP brings the data, AI compiles the native UI!"*

#![forbid(unsafe_code)]

pub mod compiler;
pub mod connectors;
pub mod hub;
pub mod live;
pub mod protocol;

pub use crate::compiler::McpUiCompiler;
pub use crate::connectors::{
    SERVER_DEV_GITHUB, SERVER_GOOGLE_WORKSPACE, SERVER_KNOWLEDGE_WIKI, SERVER_MEDIA_SPOTIFY,
    SERVER_TRAVEL_FLIGHTS, SERVER_WEATHER_GLOBAL,
};
pub use crate::hub::McpHub;
pub use crate::live::{
    fetch_frankfurter_fx_from_url, fetch_live_markets, fetch_live_markets_from_url,
    fetch_live_news, fetch_live_news_from_url, fetch_live_weather_from_endpoints,
    fetch_live_weather_open_meteo, fetch_live_wikipedia_fr, fetch_live_wikipedia_from_base,
    get_fx_rates, http_get_json, http_get_text, http_post_json, is_live_network_enabled,
    parse_rss_feed, FxRatesSnapshot, MarketAsset, MarketsSnapshot, NewsItem, NewsSnapshot,
    LIVE_HTTP_TIMEOUT, SUPPORTED_FX_CODES, XOF_PER_EUR_FIXED,
};
pub use crate::protocol::{
    JsonRpcError, JsonRpcId, JsonRpcRequest, JsonRpcResponse, McpCallOutput, McpError,
    McpResourceSpec, McpServerInfo, McpToolAccess, McpToolSpec, JSONRPC_VERSION,
    MCP_PROTOCOL_VERSION,
};

#[cfg(test)]
mod tests {
    use liquid_primitives::{
        decode_card_ast, encode_card_ast, CardValidator, PrimitiveNode,
    };
    use serde_json::json;

    use super::*;

    #[test]
    fn hub_initializes_6_builtin_connectors_with_expected_defaults() {
        let hub = McpHub::new();
        let servers = hub.list_servers();
        assert_eq!(servers.len(), 6);

        assert!(hub.is_connected(SERVER_GOOGLE_WORKSPACE));
        assert!(hub.is_connected(SERVER_WEATHER_GLOBAL));
        assert!(hub.is_connected(SERVER_KNOWLEDGE_WIKI));
        assert!(hub.is_connected(SERVER_TRAVEL_FLIGHTS));
        assert!(hub.is_connected(SERVER_DEV_GITHUB));
        assert!(!hub.is_connected(SERVER_MEDIA_SPOTIFY));

        // Disconnected Spotify returns ServerDisconnected until toggled on.
        assert!(matches!(
            hub.call_tool(SERVER_MEDIA_SPOTIFY, "get_focus_playlists", json!({})),
            Err(McpError::ServerDisconnected(_))
        ));

        let toggled = hub.toggle_server(SERVER_MEDIA_SPOTIFY).unwrap();
        assert!(toggled.connected);
        let out = hub
            .call_tool(SERVER_MEDIA_SPOTIFY, "get_focus_playlists", json!({}))
            .unwrap();
        let card = McpUiCompiler::compile_to_card(&out, 601).unwrap();
        assert!(card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::FilteredList(_))));
    }

    #[test]
    fn jsonrpc_2_0_lifecycle_and_error_codes() {
        let hub = McpHub::new();

        let init_resp = hub.handle_jsonrpc(&JsonRpcRequest::initialize(1u64));
        assert!(init_resp.is_ok());
        assert_eq!(
            init_resp.result.as_ref().unwrap()["protocolVersion"],
            MCP_PROTOCOL_VERSION
        );

        let list_resp = hub.handle_jsonrpc(&JsonRpcRequest::tools_list("req-2", None));
        assert!(list_resp.is_ok());
        assert!(
            list_resp.result.as_ref().unwrap()["tools"]
                .as_array()
                .unwrap()
                .len()
                >= 8
        );

        let call_resp = hub.handle_jsonrpc(&JsonRpcRequest::tools_call(
            3u64,
            SERVER_TRAVEL_FLIGHTS,
            "get_flight_status",
            json!({ "flight_code": "AF274" }),
        ));
        assert!(call_resp.is_ok());
        let data = &call_resp.result.as_ref().unwrap()["content"][0]["data"];
        assert_eq!(data["flight_code"], "AF274");
        assert_eq!(data["duration"], "13h45");
        assert_eq!(data["timezone_delta"], "+8h");

        // Unknown method -> -32601
        let bad_method = hub.handle_jsonrpc(&JsonRpcRequest::new(4u64, "nope/method", json!({})));
        assert_eq!(bad_method.error.unwrap().code, -32601);

        // Disconnected server -> -32001
        let disc_resp = hub.handle_jsonrpc(&JsonRpcRequest::tools_call(
            5u64,
            SERVER_MEDIA_SPOTIFY,
            "get_focus_playlists",
            json!({}),
        ));
        assert_eq!(disc_resp.error.unwrap().code, -32001);
    }

    #[test]
    fn weather_connector_covers_major_cities_and_arbitrary_city() {
        let hub = McpHub::new();
        for city in [
            "Paris",
            "Tokyo",
            "New York",
            "Dakar",
            "Londres",
            "Lyon",
            "Marseille",
            "Montréal",
            "Reykjavik",
        ] {
            let out = hub
                .call_tool(
                    SERVER_WEATHER_GLOBAL,
                    "get_forecast",
                    json!({ "city": city }),
                )
                .unwrap();
            let card = McpUiCompiler::compile_to_card(&out, 100).unwrap();
            CardValidator::validate(&card).unwrap();
            assert!(matches!(card.nodes[0], PrimitiveNode::WeatherWidget(_)));
            // Verify Binary AST roundtrip on compiled card
            let ast = encode_card_ast(&card).unwrap();
            assert_eq!(decode_card_ast(&ast).unwrap(), card);
        }
    }

    #[test]
    fn knowledge_connector_compiles_editorial_cards_and_tables() {
        let hub = McpHub::new();

        // Champs-Élysées must have image_key = Some("champs_elysees") + DataTable
        let ce_out = hub
            .call_tool(
                SERVER_KNOWLEDGE_WIKI,
                "lookup_entity",
                json!({ "query": "Les Champs-Élysées" }),
            )
            .unwrap();
        let ce_card = McpUiCompiler::compile_to_card(&ce_out, 201).unwrap();
        match &ce_card.nodes[0] {
            PrimitiveNode::KnowledgeCard(k) => {
                assert_eq!(k.image_key.as_deref(), Some("champs_elysees"));
                assert!(k.summary.contains("1,91 km"));
            }
            other => panic!("expected KnowledgeCard, got {other:?}"),
        }
        assert!(matches!(ce_card.nodes[1], PrimitiveNode::DataTable(_)));

        // Tokyo must have image_key = Some("tokyo")
        let tk_out = hub
            .call_tool(
                SERVER_KNOWLEDGE_WIKI,
                "lookup_entity",
                json!({ "query": "Tokyo" }),
            )
            .unwrap();
        let tk_card = McpUiCompiler::compile_to_card(&tk_out, 202).unwrap();
        match &tk_card.nodes[0] {
            PrimitiveNode::KnowledgeCard(k) => {
                assert_eq!(k.image_key.as_deref(), Some("tokyo"));
            }
            other => panic!("expected KnowledgeCard, got {other:?}"),
        }

        // All other curated + dynamic queries compile and validate cleanly
        for query in [
            "Emmanuel Macron",
            "La Tour Eiffel",
            "L'Intelligence Artificielle",
            "Comparatif iPhone 16 Pro vs Pixel 9 Pro",
            "Système Solaire",
            "Langage Rust",
            "Qui est Ada Lovelace ?",
            "Compare train vs avion",
            "C'est quoi la photosynthèse ?",
        ] {
            let out = hub
                .call_tool(
                    SERVER_KNOWLEDGE_WIKI,
                    "lookup_entity",
                    json!({ "query": query }),
                )
                .unwrap();
            let card = McpUiCompiler::compile_to_card(&out, 203).unwrap();
            CardValidator::validate(&card).unwrap();
            assert!(matches!(card.nodes[0], PrimitiveNode::KnowledgeCard(_)));
            assert!(matches!(card.nodes[1], PrimitiveNode::DataTable(_)));
        }
    }

    #[test]
    fn expanded_wiki_entities_return_rich_editorial_cards_and_tables() {
        let hub = McpHub::new();

        let cases = [
            ("Paris", "Paris", "20 arrondissements"),
            ("Dakar", "Dakar", "Gorée"),
            ("New York", "New York", "boroughs"),
            ("Apple", "Apple", "Cupertino"),
            ("Bitcoin & Finance", "Bitcoin & Finance", "21 millions"),
            ("Histoire de France", "Histoire de France", "1789"),
        ];

        for (idx, (query, expected_title, expected_snippet)) in cases.iter().enumerate() {
            let out = hub
                .call_tool(
                    SERVER_KNOWLEDGE_WIKI,
                    "lookup_entity",
                    json!({ "query": query }),
                )
                .unwrap();
            let card = McpUiCompiler::compile_to_card(&out, 250 + idx as u64).unwrap();
            CardValidator::validate(&card).unwrap();

            match &card.nodes[0] {
                PrimitiveNode::KnowledgeCard(k) => {
                    assert_eq!(k.entity_title, *expected_title);
                    assert!(
                        k.summary.contains(expected_snippet)
                            || k.subtitle.contains(expected_snippet)
                            || k.key_facts.iter().any(|f| f.value.contains(expected_snippet)),
                        "expected '{expected_snippet}' in KnowledgeCard for '{query}'"
                    );
                    assert!(k.key_facts.len() >= 4);
                    assert!(!k.sections.is_empty());
                    assert!(!k.sources.is_empty());
                }
                other => panic!("expected KnowledgeCard for '{query}', got {other:?}"),
            }

            match &card.nodes[1] {
                PrimitiveNode::DataTable(table) => {
                    assert!(table.columns.len() >= 3);
                    assert!(table.rows.len() >= 4);
                }
                other => panic!("expected DataTable for '{query}', got {other:?}"),
            }
        }
    }

    #[test]
    fn google_workspace_github_and_custom_mcp_server_compile_to_valid_cards() {
        let hub = McpHub::new();

        // Google Workspace read + write tools
        let emails_out = hub
            .call_tool(SERVER_GOOGLE_WORKSPACE, "list_priority_emails", json!({}))
            .unwrap();
        let emails_card = McpUiCompiler::compile_to_card(&emails_out, 301).unwrap();
        assert!(emails_card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::FilteredList(_))));

        let slots_out = hub
            .call_tool(SERVER_GOOGLE_WORKSPACE, "check_calendar_slots", json!({}))
            .unwrap();
        let slots_card = McpUiCompiler::compile_to_card(&slots_out, 302).unwrap();
        assert!(slots_card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::TimeSlotPicker(_))));

        let reply_out = hub
            .call_tool(
                SERVER_GOOGLE_WORKSPACE,
                "send_quick_reply",
                json!({
                    "thread_id": "msg_camille_01",
                    "recipient": "Camille Laurent",
                    "body": "Parfait, je confirme pour 20h15 !"
                }),
            )
            .unwrap();
        let reply_card = McpUiCompiler::compile_to_card(&reply_out, 303).unwrap();
        assert!(reply_card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::AlertBanner(_))));

        // GitHub open PRs
        let gh_out = hub
            .call_tool(SERVER_DEV_GITHUB, "list_open_prs", json!({}))
            .unwrap();
        let gh_card = McpUiCompiler::compile_to_card(&gh_out, 304).unwrap();
        assert!(gh_card
            .nodes
            .iter()
            .any(|n| matches!(n, PrimitiveNode::DataTable(_))));

        // Custom external MCP server registration & compilation
        let custom = hub
            .register_custom_server(
                "Notion Équipe",
                "https://mcp.notion.so/v1/rpc",
                "Productivité",
                vec![McpToolSpec {
                    name: "search_docs".into(),
                    description: "Recherche dans le wiki interne Notion.".into(),
                    access: McpToolAccess::Read,
                    required_scope: "notion.read".into(),
                    input_schema: json!({ "type": "object" }),
                }],
            )
            .unwrap();
        assert!(!custom.builtin);
        assert!(custom.connected);

        let custom_out = hub
            .call_tool(
                &custom.server_id,
                "search_docs",
                json!({ "query": "Roadmap Q1" }),
            )
            .unwrap();
        let custom_card = McpUiCompiler::compile_to_card(&custom_out, 305).unwrap();
        CardValidator::validate(&custom_card).unwrap();
        assert!(matches!(custom_card.nodes[0], PrimitiveNode::KnowledgeCard(_)));
        assert!(matches!(custom_card.nodes[1], PrimitiveNode::DataTable(_)));
    }

    fn spawn_one_shot_http_server(status: &str, body: String, delay_ms: u64) -> String {
        use std::io::{Read, Write};
        use std::net::{Shutdown, TcpListener};
        use std::thread;
        use std::time::Duration;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut req_bytes = Vec::with_capacity(1024);
                let mut chunk = [0u8; 1024];
                let mut expected_total: Option<usize> = None;
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            req_bytes.extend_from_slice(&chunk[..n]);
                            if expected_total.is_none() {
                                if let Some(sep) = req_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                                    let head = String::from_utf8_lossy(&req_bytes[..sep]);
                                    let content_len = head
                                        .lines()
                                        .find_map(|l| {
                                            let (k, v) = l.split_once(':')?;
                                            if k.trim().eq_ignore_ascii_case("content-length") {
                                                v.trim().parse::<usize>().ok()
                                            } else {
                                                None
                                            }
                                        })
                                        .unwrap_or(0);
                                    expected_total = Some(sep + 4 + content_len);
                                }
                            }
                            if let Some(target) = expected_total {
                                if req_bytes.len() >= target {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                if delay_ms > 0 {
                    thread::sleep(Duration::from_millis(delay_ms));
                }
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(Shutdown::Write);
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn live_connectors_parse_open_meteo_wikipedia_and_frankfurter_with_timeout_fallback() {
        use std::time::Duration;

        // 1. Frankfurter ECB FX mock server
        let fx_base = spawn_one_shot_http_server(
            "200 OK",
            json!({
                "amount": 1.0,
                "base": "EUR",
                "date": "2026-12-25",
                "rates": {
                    "USD": 1.0925,
                    "GBP": 0.8350,
                    "CHF": 0.9310,
                    "JPY": 162.4,
                    "CAD": 1.488
                }
            })
            .to_string(),
            0,
        );
        let fx = fetch_frankfurter_fx_from_url(&format!("{fx_base}/latest"), Duration::from_secs(2))
            .expect("mock Frankfurter FX");
        assert!(fx.live);
        assert_eq!(fx.source, "frankfurter_ecb");
        assert_eq!(fx.rates["EUR"], 1.0);
        assert_eq!(fx.rates["USD"], 1.0925);
        assert_eq!(fx.rates["XOF"], XOF_PER_EUR_FIXED);
        for code in SUPPORTED_FX_CODES {
            assert!(fx.rates.contains_key(*code), "missing FX code {code}");
        }

        // 2. Open-Meteo mock server (known city Paris skips geocoding hop)
        let meteo_base = spawn_one_shot_http_server(
            "200 OK",
            json!({
                "current": {
                    "temperature_2m": 15.4,
                    "apparent_temperature": 14.1,
                    "relative_humidity_2m": 68,
                    "wind_speed_10m": 18.2,
                    "weather_code": 2
                },
                "hourly": {
                    "time": ["2026-12-25T15:00", "2026-12-25T16:00", "2026-12-25T17:00"],
                    "temperature_2m": [15.4, 14.8, 13.5],
                    "precipitation_probability": [10, 20, 40]
                },
                "daily": {
                    "weather_code": [2, 0, 61],
                    "temperature_2m_max": [16.0, 14.0, 12.0],
                    "temperature_2m_min": [8.0, 6.0, 7.0],
                    "precipitation_probability_max": [25, 10, 80],
                    "uv_index_max": [3.2, 4.0, 2.0]
                }
            })
            .to_string(),
            0,
        );
        let weather_json = fetch_live_weather_from_endpoints(
            "Paris",
            &format!("{meteo_base}/geo"),
            &format!("{meteo_base}/forecast"),
            Duration::from_secs(2),
        )
        .expect("mock Open-Meteo");
        assert_eq!(weather_json["live"], true);
        assert_eq!(weather_json["temp_c"], 15);
        assert_eq!(weather_json["city"], "Paris");
        let weather_card = McpUiCompiler::compile_to_card(
            &McpCallOutput {
                server_id: SERVER_WEATHER_GLOBAL.to_string(),
                tool_name: "get_forecast".to_string(),
                payload_json: weather_json,
                duration_ms: 4,
                source_label: "Open-Meteo Direct".to_string(),
            },
            701,
        )
        .unwrap();
        CardValidator::validate(&weather_card).unwrap();

        // 3. French Wikipedia REST mock server
        let wiki_base = spawn_one_shot_http_server(
            "200 OK",
            json!({
                "type": "standard",
                "title": "Marie Curie",
                "description": "physicienne et chimiste polonaise naturalisée française",
                "extract": "Marie Skłodowska-Curie, née le 7 novembre 1867 à Varsovie et morte le 4 juillet 1934 à Passy, est une physicienne et chimiste polonaise, naturalisée française.",
                "content_urls": {
                    "desktop": { "page": "https://fr.wikipedia.org/wiki/Marie_Curie" }
                }
            })
            .to_string(),
            0,
        );
        let wiki_json = fetch_live_wikipedia_from_base(
            "Qui est Marie Curie ?",
            &wiki_base,
            Duration::from_secs(2),
        )
        .expect("mock Wikipedia FR");
        assert_eq!(wiki_json["entity_title"], "Marie Curie");
        assert_eq!(wiki_json["live"], true);
        let wiki_card = McpUiCompiler::compile_to_card(
            &McpCallOutput {
                server_id: SERVER_KNOWLEDGE_WIKI.to_string(),
                tool_name: "lookup_entity".to_string(),
                payload_json: wiki_json,
                duration_ms: 5,
                source_label: "Wikipédia FR".to_string(),
            },
            702,
        )
        .unwrap();
        CardValidator::validate(&wiki_card).unwrap();

        // 4. Strict timeout handling: stalled mock server fails cleanly within budget
        let slow_base = spawn_one_shot_http_server("200 OK", "{}".to_string(), 400);
        let err = fetch_frankfurter_fx_from_url(
            &format!("{slow_base}/latest"),
            Duration::from_millis(120),
        );
        assert!(err.is_err(), "stalled upstream must fail on timeout");

        // 5. Default offline fallback in tests never touches network and returns all 7 FX rates
        let hub = McpHub::new();
        let fx_out = hub
            .call_tool(SERVER_KNOWLEDGE_WIKI, "get_fx_rates", json!({}))
            .unwrap();
        assert_eq!(fx_out.payload_json["base"], "EUR");
        assert_eq!(fx_out.payload_json["rates"]["XOF"], XOF_PER_EUR_FIXED);
    }

    #[test]
    fn live_markets_coingecko_parser_and_offline_fallback() {
        use std::time::Duration;

        // 1. Offline reference in test mode never hits the network
        let offline = fetch_live_markets();
        assert!(!offline.live);
        assert_eq!(offline.source, "markets_reference_offline");
        assert_eq!(offline.assets.len(), 4);
        assert_eq!(offline.assets[0].symbol, "BTC");
        assert_eq!(offline.assets[3].symbol, "XAU");
        for asset in &offline.assets {
            assert_eq!(asset.sparkline.len(), 7);
            assert!(asset.price_eur > 0.0 && asset.price_usd > 0.0);
        }

        // 2. Live CoinGecko JSON payload from local mock HTTP server
        let mock_base = spawn_one_shot_http_server(
            "200 OK",
            json!({
                "bitcoin": { "eur": 91250.45, "usd": 98550.49, "eur_24h_change": 3.25 },
                "ethereum": { "eur": 3290.10, "usd": 3553.31, "eur_24h_change": -1.12 },
                "solana": { "eur": 192.80, "usd": 208.22, "eur_24h_change": 4.88 }
            })
            .to_string(),
            0,
        );
        let live = fetch_live_markets_from_url(
            &format!("{mock_base}/simple/price"),
            Duration::from_secs(2),
        )
        .expect("mock CoinGecko markets");
        assert!(live.live);
        assert_eq!(live.source, "coingecko");
        assert_eq!(live.assets.len(), 4);
        assert_eq!(live.assets[0].symbol, "BTC");
        assert_eq!(live.assets[0].price_eur, 91_250.45);
        assert_eq!(live.assets[0].change_24h_pct, 3.25);
        assert_eq!(live.assets[1].symbol, "ETH");
        assert_eq!(live.assets[2].symbol, "SOL");
        assert_eq!(live.assets[3].symbol, "XAU");
    }

    #[test]
    fn live_news_rss_and_atom_parser_handles_cdata_entities_and_offline_fallback() {
        use std::time::Duration;

        // 1. Offline editorial fallback in test mode
        let offline = fetch_live_news();
        assert!(!offline.live);
        assert_eq!(offline.source, "editorial_offline_fallback");
        assert!(offline.items.len() >= 4);

        // 2. Live RSS feed with CDATA, HTML tags, and entities
        let rss_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel><title>Franceinfo</title>
<item>
  <title><![CDATA[Énergie &amp; climat : nouveau cap européen]]></title>
  <description><![CDATA[<p>L&#039;Union européenne renforce ses interconnexions &laquo; vertes &raquo;.</p>]]></description>
  <category>Économie</category>
  <link>https://www.francetvinfo.fr/economie/energie.html</link>
  <pubDate>Fri, 25 Dec 2026 10:00:00 +0100</pubDate>
</item>
<item>
  <title>Tech : l&#233;g&#232;ret&#233; des assistants locaux</title>
  <description>Une nouvelle génération d&apos;interfaces rapides.</description>
  <link>https://www.francetvinfo.fr/tech/ia.html</link>
</item>
</channel></rss>"#;

        let mock_rss = spawn_one_shot_http_server("200 OK", rss_xml.to_string(), 0);
        let live = fetch_live_news_from_url(&format!("{mock_rss}/titres.rss"), Duration::from_secs(2))
            .expect("mock RSS news");
        assert!(live.live);
        assert_eq!(live.source, "franceinfo_rss");
        assert_eq!(live.items.len(), 2);
        assert_eq!(live.items[0].title, "Énergie & climat : nouveau cap européen");
        assert!(live.items[0].summary.contains("L'Union européenne"));
        assert!(!live.items[0].summary.contains("<p>"));
        assert_eq!(live.items[0].category, "Économie");
        assert_eq!(live.items[1].title, "Tech : légèreté des assistants locaux");

        // 3. Atom <entry> fallback with self-closing <link href="..."/>
        let atom_xml = r#"<feed><entry><title>Atom Headline</title><summary>Résumé Atom</summary><link href="https://example.org/atom"/></entry></feed>"#;
        let atom_items = parse_rss_feed(atom_xml, "AtomSource", 5);
        assert_eq!(atom_items.len(), 1);
        assert_eq!(atom_items[0].title, "Atom Headline");
        assert_eq!(atom_items[0].url, "https://example.org/atom");
    }

    #[test]
    fn http_post_json_sends_headers_and_parses_response() {
        use std::time::Duration;

        let mock_post = spawn_one_shot_http_server(
            "200 OK",
            json!({ "ok": true, "model": "gemini-2.5-flash" }).to_string(),
            0,
        );
        let resp = http_post_json(
            &format!("{mock_post}/v1/generate"),
            &[("Authorization", "Bearer test-token")],
            &json!({ "prompt": "bonjour" }),
            Duration::from_secs(2),
        )
        .expect("mock HTTP POST JSON");
        assert_eq!(resp["ok"], true);
        assert_eq!(resp["model"], "gemini-2.5-flash");
    }
}
