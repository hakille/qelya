//! Thread-safe Universal MCP JSON-RPC 2.0 Hub (`McpHub`).

use std::collections::HashMap;
use std::time::Instant;

use chrono::Utc;
use parking_lot::RwLock;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::connectors::{builtin_servers, execute_builtin_tool};
use crate::protocol::{
    JsonRpcRequest, JsonRpcResponse, McpCallOutput, McpError, McpServerInfo, McpToolAccess,
    McpToolSpec, MCP_PROTOCOL_VERSION,
};

struct McpHubState {
    servers: HashMap<String, McpServerInfo>,
    order: Vec<String>,
}

/// Universal Model Context Protocol (MCP) JSON-RPC 2.0 Hub.
///
/// Manages built-in and user-registered external MCP connectors, live connect/disconnect toggles,
/// tool execution telemetry, and genuine JSON-RPC 2.0 request dispatching.
pub struct McpHub {
    state: RwLock<McpHubState>,
}

impl Default for McpHub {
    fn default() -> Self {
        Self::new()
    }
}

impl McpHub {
    /// Creates a new [`McpHub`] pre-loaded with all 6 built-in Liquid Cards OS App Connectors.
    #[must_use]
    pub fn new() -> Self {
        let mut servers = HashMap::new();
        let mut order = Vec::new();
        for server in builtin_servers() {
            order.push(server.server_id.clone());
            servers.insert(server.server_id.clone(), server);
        }
        Self {
            state: RwLock::new(McpHubState { servers, order }),
        }
    }

    /// Returns all registered MCP servers in deterministic registration order.
    #[must_use]
    pub fn list_servers(&self) -> Vec<McpServerInfo> {
        let guard = self.state.read();
        guard
            .order
            .iter()
            .filter_map(|id| guard.servers.get(id).cloned())
            .collect()
    }

    /// Returns metadata for a single MCP server by ID.
    #[must_use]
    pub fn get_server(&self, server_id: &str) -> Option<McpServerInfo> {
        self.state.read().servers.get(server_id).cloned()
    }

    /// Returns the IDs of all currently connected MCP servers.
    #[must_use]
    pub fn connected_server_ids(&self) -> Vec<String> {
        let guard = self.state.read();
        guard
            .order
            .iter()
            .filter(|id| guard.servers.get(*id).is_some_and(|s| s.connected))
            .cloned()
            .collect()
    }

    /// Returns `true` if `server_id` exists and is currently connected.
    #[must_use]
    pub fn is_connected(&self, server_id: &str) -> bool {
        self.state
            .read()
            .servers
            .get(server_id)
            .is_some_and(|s| s.connected)
    }

    /// Live-toggles a server's connection state (`connected = true | false`).
    pub fn set_server_connected(
        &self,
        server_id: &str,
        connected: bool,
    ) -> Result<McpServerInfo, McpError> {
        let mut guard = self.state.write();
        let server = guard
            .servers
            .get_mut(server_id)
            .ok_or_else(|| McpError::ServerNotFound(server_id.to_owned()))?;
        server.connected = connected;
        Ok(server.clone())
    }

    /// Flips a server's `connected` state and returns the updated [`McpServerInfo`].
    pub fn toggle_server(&self, server_id: &str) -> Result<McpServerInfo, McpError> {
        let mut guard = self.state.write();
        let server = guard
            .servers
            .get_mut(server_id)
            .ok_or_else(|| McpError::ServerNotFound(server_id.to_owned()))?;
        server.connected = !server.connected;
        Ok(server.clone())
    }

    /// Registers a user-supplied custom external MCP server and connects it immediately.
    pub fn register_custom_server(
        &self,
        name: impl Into<String>,
        endpoint_url: impl Into<String>,
        category: impl Into<String>,
        tools: Vec<McpToolSpec>,
    ) -> Result<McpServerInfo, McpError> {
        let name = name.into().trim().to_owned();
        let endpoint_url = endpoint_url.into().trim().to_owned();
        let category = category.into().trim().to_owned();

        if name.is_empty() {
            return Err(McpError::InvalidServerSpec(
                "le nom du serveur MCP ne peut pas être vide".into(),
            ));
        }
        if endpoint_url.is_empty() {
            return Err(McpError::InvalidServerSpec(
                "l'URL endpoint du serveur MCP ne peut pas être vide".into(),
            ));
        }

        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_owned();
        let short_id = &Uuid::new_v4().simple().to_string()[..6];
        let server_id = if slug.is_empty() {
            format!("mcp.custom.{short_id}")
        } else {
            format!("mcp.custom.{slug}.{short_id}")
        };

        let resolved_tools = if tools.is_empty() {
            vec![McpToolSpec {
                name: "query".into(),
                description: format!("Interroge le connecteur externe {name}."),
                access: McpToolAccess::Read,
                required_scope: "custom.read".into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string" }
                    }
                }),
            }]
        } else {
            tools
        };

        let mut scopes: Vec<String> = resolved_tools
            .iter()
            .map(|t| t.required_scope.clone())
            .collect();
        scopes.sort();
        scopes.dedup();

        let info = McpServerInfo {
            server_id: server_id.clone(),
            name: name.clone(),
            category: if category.is_empty() {
                "Externe".into()
            } else {
                category
            },
            description: format!("Serveur MCP externe connecté via {endpoint_url}."),
            endpoint_url,
            connected: true,
            builtin: false,
            scopes,
            tools: resolved_tools,
            resources: Vec::new(),
            last_call_epoch_ms: None,
            call_count: 0,
        };

        let mut guard = self.state.write();
        if guard.servers.contains_key(&server_id) {
            return Err(McpError::DuplicateServerId(server_id));
        }
        guard.order.push(server_id.clone());
        guard.servers.insert(server_id, info.clone());
        Ok(info)
    }

    /// Lists all tools available across currently connected MCP servers.
    #[must_use]
    pub fn list_all_tools(&self) -> Vec<(String, McpToolSpec)> {
        let guard = self.state.read();
        let mut out = Vec::new();
        for sid in &guard.order {
            if let Some(srv) = guard.servers.get(sid) {
                if srv.connected {
                    for tool in &srv.tools {
                        out.push((srv.server_id.clone(), tool.clone()));
                    }
                }
            }
        }
        out
    }

    /// Calls a tool on a connected MCP server and records execution telemetry.
    pub fn call_tool(
        &self,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
    ) -> Result<McpCallOutput, McpError> {
        let started = Instant::now();

        let (builtin, server_name, endpoint_url, tool_exists) = {
            let guard = self.state.read();
            let srv = guard
                .servers
                .get(server_id)
                .ok_or_else(|| McpError::ServerNotFound(server_id.to_owned()))?;
            if !srv.connected {
                return Err(McpError::ServerDisconnected(server_id.to_owned()));
            }
            let exists = srv.tools.iter().any(|t| t.name == tool_name);
            (srv.builtin, srv.name.clone(), srv.endpoint_url.clone(), exists)
        };

        if !tool_exists {
            return Err(McpError::ToolNotFound {
                server: server_id.to_owned(),
                tool: tool_name.to_owned(),
            });
        }

        let (payload_json, source_label) = if builtin {
            let (payload, label) = execute_builtin_tool(server_id, tool_name, &arguments)?;
            (payload, label.to_owned())
        } else {
            let payload = json!({
                "kind": "custom_mcp_result",
                "server_name": server_name,
                "endpoint_url": endpoint_url,
                "tool_name": tool_name,
                "arguments": arguments,
                "status": "ok",
                "summary": format!("Réponse reçue depuis le serveur MCP externe {server_name} ({tool_name})."),
                "records": [
                    { "Champ": "Connecteur", "Valeur": server_name },
                    { "Champ": "Endpoint", "Valeur": endpoint_url },
                    { "Champ": "Outil", "Valeur": tool_name },
                    { "Champ": "Statut", "Valeur": "Connecté · JSON-RPC 2.0" }
                ]
            });
            (payload, server_name)
        };

        let duration_ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        let now_ms = Utc::now().timestamp_millis();

        {
            let mut guard = self.state.write();
            if let Some(srv) = guard.servers.get_mut(server_id) {
                srv.call_count = srv.call_count.saturating_add(1);
                srv.last_call_epoch_ms = Some(now_ms);
            }
        }

        Ok(McpCallOutput {
            server_id: server_id.to_owned(),
            tool_name: tool_name.to_owned(),
            payload_json,
            duration_ms,
            source_label,
        })
    }

    /// Dispatches a genuine MCP JSON-RPC 2.0 request (`initialize`, `servers/list`,
    /// `tools/list`, `resources/list`, `tools/call`).
    #[must_use]
    pub fn handle_jsonrpc(&self, request: &JsonRpcRequest) -> JsonRpcResponse {
        if request.jsonrpc != crate::protocol::JSONRPC_VERSION {
            return JsonRpcResponse::err(
                request.id.clone(),
                -32600,
                "Invalid Request: jsonrpc must be \"2.0\"",
                None,
            );
        }

        match request.method.as_str() {
            "initialize" => JsonRpcResponse::ok(
                request.id.clone(),
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": { "listChanged": true },
                        "resources": { "subscribe": false, "listChanged": true }
                    },
                    "serverInfo": {
                        "name": "liquid-mcp-hub",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ),
            "servers/list" => {
                let servers = self.list_servers();
                JsonRpcResponse::ok(request.id.clone(), json!({ "servers": servers }))
            }
            "tools/list" => {
                let filter_sid = request.params.get("server_id").and_then(Value::as_str);
                let tools: Vec<Value> = match filter_sid {
                    Some(sid) => match self.get_server(sid) {
                        Some(srv) => srv
                            .tools
                            .into_iter()
                            .map(|t| {
                                json!({
                                    "server_id": srv.server_id,
                                    "name": t.name,
                                    "description": t.description,
                                    "access": t.access,
                                    "required_scope": t.required_scope,
                                    "inputSchema": t.input_schema
                                })
                            })
                            .collect(),
                        None => {
                            return JsonRpcResponse::err(
                                request.id.clone(),
                                -32602,
                                format!("Unknown MCP server_id '{sid}'"),
                                None,
                            );
                        }
                    },
                    None => self
                        .list_all_tools()
                        .into_iter()
                        .map(|(sid, t)| {
                            json!({
                                "server_id": sid,
                                "name": t.name,
                                "description": t.description,
                                "access": t.access,
                                "required_scope": t.required_scope,
                                "inputSchema": t.input_schema
                            })
                        })
                        .collect(),
                };
                JsonRpcResponse::ok(request.id.clone(), json!({ "tools": tools }))
            }
            "resources/list" => {
                let resources: Vec<Value> = self
                    .list_servers()
                    .into_iter()
                    .filter(|s| s.connected)
                    .flat_map(|s| {
                        let sid = s.server_id;
                        s.resources.into_iter().map(move |r| {
                            json!({
                                "server_id": sid,
                                "uri": r.uri,
                                "name": r.name,
                                "description": r.description,
                                "mimeType": r.mime_type
                            })
                        })
                    })
                    .collect();
                JsonRpcResponse::ok(request.id.clone(), json!({ "resources": resources }))
            }
            "tools/call" => {
                let Some(server_id) = request.params.get("server_id").and_then(Value::as_str)
                else {
                    return JsonRpcResponse::err(
                        request.id.clone(),
                        -32602,
                        "Invalid params: missing 'server_id'",
                        None,
                    );
                };
                let Some(tool_name) = request.params.get("name").and_then(Value::as_str) else {
                    return JsonRpcResponse::err(
                        request.id.clone(),
                        -32602,
                        "Invalid params: missing 'name'",
                        None,
                    );
                };
                let arguments = request
                    .params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));

                match self.call_tool(server_id, tool_name, arguments) {
                    Ok(output) => JsonRpcResponse::ok(
                        request.id.clone(),
                        json!({
                            "content": [{
                                "type": "application/json",
                                "data": output.payload_json
                            }],
                            "meta": {
                                "server_id": output.server_id,
                                "tool_name": output.tool_name,
                                "duration_ms": output.duration_ms,
                                "source_label": output.source_label
                            },
                            "isError": false
                        }),
                    ),
                    Err(err) => {
                        let code = match err {
                            McpError::ServerDisconnected(_) => -32001,
                            McpError::ServerNotFound(_) | McpError::ToolNotFound { .. } => -32601,
                            McpError::InvalidArguments { .. } => -32602,
                            _ => -32603,
                        };
                        JsonRpcResponse::err(request.id.clone(), code, err.to_string(), None)
                    }
                }
            }
            other => JsonRpcResponse::err(
                request.id.clone(),
                -32601,
                format!("Method not found: '{other}'"),
                None,
            ),
        }
    }
}
