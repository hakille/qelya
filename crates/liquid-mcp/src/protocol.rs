//! Genuine Model Context Protocol (MCP) JSON-RPC 2.0 wire types and hub errors.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// Standard JSON-RPC 2.0 protocol version string.
pub const JSONRPC_VERSION: &str = "2.0";

/// Standard MCP protocol revision advertised during `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

/// JSON-RPC 2.0 request/response identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JsonRpcId {
    Number(u64),
    Text(String),
}

impl From<u64> for JsonRpcId {
    fn from(value: u64) -> Self {
        Self::Number(value)
    }
}

impl From<&str> for JsonRpcId {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl From<String> for JsonRpcId {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

/// JSON-RPC 2.0 request envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: JsonRpcId,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

impl JsonRpcRequest {
    /// Creates a new JSON-RPC 2.0 request.
    #[must_use]
    pub fn new(id: impl Into<JsonRpcId>, method: impl Into<String>, params: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id: id.into(),
            method: method.into(),
            params,
        }
    }

    /// Creates an MCP `initialize` handshake request.
    #[must_use]
    pub fn initialize(id: impl Into<JsonRpcId>) -> Self {
        Self::new(
            id,
            "initialize",
            serde_json::json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "clientInfo": {
                    "name": "liquid-cards-os",
                    "version": "0.1.0"
                }
            }),
        )
    }

    /// Creates an MCP `tools/list` request, optionally scoped to a single `server_id`.
    #[must_use]
    pub fn tools_list(id: impl Into<JsonRpcId>, server_id: Option<&str>) -> Self {
        let params = match server_id {
            Some(sid) => serde_json::json!({ "server_id": sid }),
            None => serde_json::json!({}),
        };
        Self::new(id, "tools/list", params)
    }

    /// Creates an MCP `tools/call` request targeting `(server_id, tool_name, arguments)`.
    #[must_use]
    pub fn tools_call(
        id: impl Into<JsonRpcId>,
        server_id: &str,
        tool_name: &str,
        arguments: Value,
    ) -> Self {
        Self::new(
            id,
            "tools/call",
            serde_json::json!({
                "server_id": server_id,
                "name": tool_name,
                "arguments": arguments
            }),
        )
    }
}

/// JSON-RPC 2.0 error object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// JSON-RPC 2.0 response envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: JsonRpcId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    /// Builds a successful JSON-RPC 2.0 response.
    #[must_use]
    pub fn ok(id: JsonRpcId, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            result: Some(result),
            error: None,
        }
    }

    /// Builds an error JSON-RPC 2.0 response.
    #[must_use]
    pub fn err(id: JsonRpcId, code: i32, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_owned(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data,
            }),
        }
    }

    /// Returns `true` if this response carries a `result` and no `error`.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.error.is_none() && self.result.is_some()
    }
}

/// Access mode for an MCP tool (used by the Proactive Autonomy Gate to classify risk).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpToolAccess {
    /// Read-only inspection or search (safe, non-mutating).
    Read,
    /// Mutating action (sending email, rescheduling calendar, modifying external state).
    Write,
}

/// Specification of a single tool exposed by an MCP server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpToolSpec {
    pub name: String,
    pub description: String,
    pub access: McpToolAccess,
    pub required_scope: String,
    pub input_schema: Value,
}

/// Specification of a resource exposed by an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpResourceSpec {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub mime_type: String,
}

/// Metadata and live runtime status of a registered MCP server connector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpServerInfo {
    pub server_id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub endpoint_url: String,
    pub connected: bool,
    pub builtin: bool,
    pub scopes: Vec<String>,
    pub tools: Vec<McpToolSpec>,
    pub resources: Vec<McpResourceSpec>,
    pub last_call_epoch_ms: Option<i64>,
    pub call_count: u64,
}

/// Output produced by executing a tool on an MCP server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct McpCallOutput {
    pub server_id: String,
    pub tool_name: String,
    pub payload_json: Value,
    pub duration_ms: u64,
    pub source_label: String,
}

/// Errors returned by [`crate::McpHub`] and [`crate::McpUiCompiler`].
#[derive(Debug, Error)]
pub enum McpError {
    #[error("MCP server '{0}' not found")]
    ServerNotFound(String),

    #[error("MCP server '{0}' is currently disconnected")]
    ServerDisconnected(String),

    #[error("tool '{tool}' not found on MCP server '{server}'")]
    ToolNotFound { server: String, tool: String },

    #[error("invalid arguments for tool '{tool}': {reason}")]
    InvalidArguments { tool: String, reason: String },

    #[error("MCP server '{0}' is already registered")]
    DuplicateServerId(String),

    #[error("invalid custom MCP server specification: {0}")]
    InvalidServerSpec(String),

    #[error("failed to compile MCP output into CardSchema: {0}")]
    CompilationFailed(String),

    #[error("compiled CardSchema failed validation: {0}")]
    ValidationFailed(#[from] liquid_primitives::ValidationError),
}
