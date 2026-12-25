//! Universal Model Context Protocol (MCP) JSON-RPC 2.0 Hub & Generative UI Compiler
//! for Liquid Cards OS.
//!
//! Core thesis: *"MCP brings the data, AI compiles the native UI!"*

#![forbid(unsafe_code)]

pub mod compiler;
pub mod connectors;
pub mod hub;
pub mod protocol;

pub use crate::compiler::McpUiCompiler;
pub use crate::connectors::{
    SERVER_DEV_GITHUB, SERVER_GOOGLE_WORKSPACE, SERVER_KNOWLEDGE_WIKI, SERVER_MEDIA_SPOTIFY,
    SERVER_TRAVEL_FLIGHTS, SERVER_WEATHER_GLOBAL,
};
pub use crate::hub::McpHub;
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
}
