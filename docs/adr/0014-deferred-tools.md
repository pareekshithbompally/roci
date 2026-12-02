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
