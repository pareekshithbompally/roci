# 0014. Deferred tools are hidden per turn, and tool_search reveals them

Status: accepted, 2026-12-02

## Context
The TS layer deferred MCP tools: they were not sent to the model until it asked for them through the AI SDK's built-in `tool_search`. Rig 0.47.1 has no deferred tools.

## Decision
- `ai::tools::tool_search` is our own tool: it searches the deferred tools' names and descriptions and returns the matches' names and schemas.
- Every tool, built-in and MCP, is registered with the agent. The agent hook (ADR 0013) narrows each turn with `RequestPatch.active_tools` to the built-in tools, `tool_search`, and the deferred tools `tool_search` has revealed earlier in the run.
- MCP tools keep their approval gate and cancel, as before.

## Consequences
A model sees an MCP tool only after asking for it, as before. The narrowing intersects with any other hook's allow-list.

## Amendment, 2026-12-08: only connected apps' tools are deferred; found tools stay for the chat
- Every built-in tool is always sent (find, read, show, suggest_todo, suggest_memory, generate_image). `active_tools`
  removes hidden tools' definitions from the request, and a changed tool list invalidates a provider's whole prompt
  cache (Anthropic: "Modifying tool definitions … invalidates the entire cache"). Deferring the built-ins also cost a
  `tool_search` call per reply: 7 searches against 1 `show` call in the app's chats.
- Connected apps' (MCP) tools stay deferred: their number is open-ended (Anthropic defers whole MCP servers too).
- A reply starts with the app tools the chat's earlier `tool_search` results revealed (`revealed_tools` in each stored
  result), so the tool list only grows within a chat: at most one cache miss per tool found, none per reply.
- Not adopted: each provider's own tool search (Anthropic `defer_loading`, OpenAI Responses `tool_search`), which
  keeps the tool list fixed by putting found tools in the conversation. Rig 0.47.1 has no cross-provider form of it.
