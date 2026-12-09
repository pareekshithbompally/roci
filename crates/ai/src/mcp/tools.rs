//! Connected MCP servers' tools as the agent's tools: deferred (docs/adr/0014), each call behind the approval gate
//! ("Run tools without asking", per-server "Always allow", else the user is asked) and cancellable. Listing never
//! fails: a failure leaves the built-in tools only.
//!
//! A call is cancelled when the run is dropped (the chat stopped: the approval prompt and the call are dropped with it),
//! or through [`McpClient::cancel_tool_call`] with the token the call registered.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use roci_core::library::gallery::{AudioFacts, ImageFacts};
use roci_core::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::client::{McpClient, McpMedia, McpToolInfo};
use super::config::McpSettings;
use crate::providers::{NewMedia, save_image_media, save_media_asset};
use crate::tools::{AgentTool, MediaKind, ToolContext, ToolMedia, ToolRegistry, ToolResult, ToolResultMeta, fail, ok};
use crate::{Error, Result};

/// Characters of tool arguments shown in the approval prompt.
const APPROVAL_ARGS_PREVIEW_CHARS: usize = 400;

/// What the model is told when the user said no.
const DECLINED: &str = "The user declined to run this tool. Do not retry it; continue without it.";

/// Stable key for one MCP tool in saved preferences (the tools the user switched off).
pub fn make_mcp_tool_key(server: &str, tool: &str) -> String {
    format!("{server}/{tool}")
}

/// One call waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct McpApprovalRequest {
    pub call_id: String,
    pub tool_name: String,
    pub server_name: String,
    /// The name its call row has (`McpToolInfo::offered_as`): unique in the reply, so the row shows it waits.
    pub offered_as: String,
    /// The arguments as pretty JSON, cut to the prompt's length.
    pub args_preview: String,
}

/// The user's answer to one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpDecision {
    Allow,
    /// Allow, and every later call to this server's tools (saved as a trusted server).
    AllowAlways,
    Deny,
}

/// Asks the user whether an MCP tool may run (the app's prompt).
pub trait McpApprover: Send + Sync {
    fn ask_mcp_tool(&self, request: McpApprovalRequest) -> BoxFuture<'_, McpDecision>;
}

/// One gate per turn: an "always allow" answer covers the rest of the turn too.
struct ApprovalGate {
    allow_all: bool,
    trusted: parking_lot::Mutex<HashSet<String>>,
    approver: Arc<dyn McpApprover>,
    client: McpClient,
}

impl ApprovalGate {
    async fn allow_call(&self, tool: &McpToolInfo, args: &Value) -> bool {
        if self.allow_all || self.trusted.lock().contains(&tool.server) {
            return true;
        }
        let preview: String = serde_json::to_string_pretty(args)
            .unwrap_or_default()
            .chars()
            .take(APPROVAL_ARGS_PREVIEW_CHARS)
            .collect();
        let decision = self
            .approver
            .ask_mcp_tool(McpApprovalRequest {
                call_id: uuid::Uuid::new_v4().to_string(),
                tool_name: tool.name.clone(),
                server_name: tool.server.clone(),
                offered_as: tool.offered_as.clone(),
                args_preview: preview,
            })
            .await;
        if decision == McpDecision::AllowAlways {
            self.trusted.lock().insert(tool.server.clone());
            // A failed write still allows this call.
            if let Err(error) = self.client.trust_server(&tool.server).await {
                tracing::error!("Failed to save tool permission: {error}");
            }
        }
        decision != McpDecision::Deny
    }
}

/// One connected MCP tool as the agent calls it.
struct McpAgentTool {
    info: McpToolInfo,
    client: McpClient,
    gate: Arc<ApprovalGate>,
    /// Where an image it returns is saved, to be shown where it ran.
    store: Store,
}

impl McpAgentTool {
    /// Saves an image or audio the tool returned, to be shown where it ran; one that can't be saved is left out.
    async fn save_media(&self, returned: &McpMedia) -> Option<ToolMedia> {
        let alt = format!("{} · {}", self.info.server, self.info.name);
        let saved = match returned.kind {
            // The image's one stored shape: the server made it, with its tool, as a provider and model would.
            MediaKind::Image => {
                let facts = ImageFacts {
                    provider: self.info.server.clone(),
                    model: self.info.name.clone(),
                    ..ImageFacts::default()
                };
                save_image_media(&self.store, &returned.bytes, &facts, alt).await
            }
            MediaKind::Audio => match serde_json::to_string(&AudioFacts::default()) {
                Ok(meta) => {
                    let media = NewMedia {
                        kind: MediaKind::Audio,
                        bytes: &returned.bytes,
                        media_type: &returned.mime_type,
                        duration_seconds: None,
                        meta,
                    };
                    save_media_asset(&self.store, media, alt).await
                }
                Err(error) => Err(error.into()),
            },
        };
        saved
            .inspect_err(|error| tracing::warn!("{} returned a file that wasn't saved: {error}", self.info.name))
            .ok()
    }
}

impl AgentTool for McpAgentTool {
    #[expect(
        clippy::misnamed_getters,
        reason = "the model calls it by its offered name, not its name on the server"
    )]
    fn name(&self) -> &str {
        &self.info.offered_as
    }

    fn description(&self) -> String {
        describe_mcp_tool(&self.info)
    }

    fn parameters(&self) -> Value {
        read_mcp_tool_parameters(&self.info)
    }

    fn execute<'a>(&'a self, args: Value, _context: &'a ToolContext) -> BoxFuture<'a, Result<ToolResult>> {
        Box::pin(async move {
            if !self.gate.allow_call(&self.info, &args).await {
                return Ok(fail(DECLINED));
            }
            let arguments = match args {
                Value::Object(map) => Some(map),
                _ => None,
            };
            let token = uuid::Uuid::new_v4().to_string();
            let output = self
                .client
                .call_mcp_tool(&self.info.server, &self.info.name, arguments, &token)
                .await
                .map_err(|error| Error::Tool {
                    tool: self.info.name.clone(),
                    message: match error {
                        Error::Mcp(message) => message,
                        other => other.to_string(),
                    },
                })?;
            if output.is_error {
                return Ok(fail(output.text));
            }
            let mut media = Vec::new();
            for returned in &output.media {
                media.extend(self.save_media(returned).await);
            }
            Ok(ok(
                output.text,
                ToolResultMeta {
                    media,
                    ..ToolResultMeta::default()
                },
            ))
        })
    }

    /// The client bounds the call; the approval prompt may wait on the user, so the bridge must not time it out.
    fn timeout(&self) -> Option<Duration> {
        None
    }

    /// The client caps the output (Settings › MCP).
    fn max_result_chars(&self) -> Option<usize> {
        None
    }

    fn source(&self) -> Option<&str> {
        Some(&self.info.server)
    }

    fn deferred(&self) -> bool {
        true
    }
}

/// A tool's description as the model reads it, led by its server so `tool_search` finds an app's tools by its name.
fn describe_mcp_tool(tool: &McpToolInfo) -> String {
    match tool.description.as_deref().filter(|d| !d.is_empty()) {
        Some(description) => format!("{}: {description}", tool.server),
        None => format!(
            "{}: Tool \"{}\" from the {} MCP server.",
            tool.server, tool.name, tool.server
        ),
    }
}

/// A tool's schema as sent: providers reject one without `type: object` and `properties`.
fn read_mcp_tool_parameters(tool: &McpToolInfo) -> Value {
    let mut schema = match &tool.input_schema {
        Value::Object(map) => map.clone(),
        _ => Map::new(),
    };
    let properties = schema
        .get("properties")
        .filter(|p| !p.is_null())
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    schema.insert("type".into(), Value::String("object".into()));
    schema.insert("properties".into(), properties);
    Value::Object(schema)
}

/// What a tool costs each message it is sent with, in tokens, as the model is sent it.
pub fn estimate_mcp_tool_tokens(tool: &McpToolInfo) -> usize {
    crate::tools::estimate_schema_tokens(
        &tool.offered_as,
        &describe_mcp_tool(tool),
        &read_mcp_tool_parameters(tool),
    )
}

/// Connected MCP tools minus those switched off (`disabled_keys`, by [`make_mcp_tool_key`]) and those only a screen may
/// call; `reserved_names` (the built-in tools) win any name clash.
pub async fn load_mcp_tools(
    client: &McpClient,
    reserved_names: &BTreeSet<String>,
    settings: &McpSettings,
    disabled_keys: &BTreeSet<String>,
    approver: Arc<dyn McpApprover>,
    store: &Store,
) -> Vec<Arc<dyn AgentTool>> {
    let gate = Arc::new(ApprovalGate {
        allow_all: settings.allow_all_tools,
        trusted: parking_lot::Mutex::new(settings.trusted_servers.iter().cloned().collect()),
        approver,
        client: client.clone(),
    });
    client
        .list_mcp_tools()
        .await
        .into_iter()
        .filter(|tool| !disabled_keys.contains(&make_mcp_tool_key(&tool.server, &tool.name)))
        .filter(|tool| !tool.app_only)
        .filter(|tool| {
            let clashes = reserved_names.contains(&tool.offered_as);
            if clashes {
                tracing::warn!("Skipping tool that shadows a built-in: {}/{}", tool.server, tool.name);
            }
            !clashes
        })
        .map(|info| {
            Arc::new(McpAgentTool {
                info,
                client: client.clone(),
                gate: Arc::clone(&gate),
                store: store.clone(),
            }) as Arc<dyn AgentTool>
        })
        .collect()
}

/// Adds the connected MCP tools to a turn's `registry`, as deferred tools; the registry's own tools win any name clash.
pub async fn register_mcp_tools(
    registry: &mut ToolRegistry,
    client: &McpClient,
    settings: &McpSettings,
    disabled_keys: &BTreeSet<String>,
    approver: Arc<dyn McpApprover>,
    store: &Store,
) {
    let reserved: BTreeSet<String> = registry.list_tool_names().into_iter().collect();
    for tool in load_mcp_tools(client, &reserved, settings, disabled_keys, approver, store).await {
        if let Err(error) = registry.register_tool(tool) {
            tracing::warn!("MCP tool not added: {error}");
        }
    }
}
