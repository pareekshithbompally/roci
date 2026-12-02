# 0005. MCP Apps screens are dropped

Status: accepted, 2026-12-02

## Context
MCP Apps are HTML screens (`ui://` resources) shown in a web view, both from connected servers and from Roci's own server. The conventions forbid web views.

## Decision
Drop them: `mcp/apps.rs`, the `mcp-app://` scheme and Roci's own screen resources are deleted. Tool results from MCP servers still come through as text and structured content.

## Consequences
Servers that rely on a screen show their text result instead. Bringing screens back needs an ADR that changes the web-view rule.
