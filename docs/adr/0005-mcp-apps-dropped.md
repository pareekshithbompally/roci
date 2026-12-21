# 0005. MCP Apps screens are deferred

Status: deferred, 2026-12-02

## Context
MCP Apps are HTML screens (`ui://` resources) shown in a web view, both from connected servers and from Roci's own server. The conventions forbid web views.

## Decision
Not in Phase 1: `mcp/apps.rs`, the `mcp-app://` scheme and Roci's own screen resources are not ported. Tool results from MCP servers still come through as text and structured content.

MCP Apps may come back later through a sandboxed web view limited to MCP App panels. That needs its own ADR, which also changes the web-view rule in the conventions.

## Consequences
Until then, servers that rely on a screen show their text result instead.

## Note, 2026-12-21
ADR 0035 allows one sandboxed web view, for an artifact's page only. MCP Apps stay deferred.
