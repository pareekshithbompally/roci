# 0004. Roci stays an MCP server, in ai::mcp

Status: accepted, 2026-12-02

## Context
`src-tauri/src/mcp_server` makes Roci an MCP server for Claude Code, Codex and OpenCode. The agent runs `Roci mcp`, which pipes stdio to a Unix socket where the app serves tools. Rust defined no tools: every call went to the webview and back.

## Decision
- Keep it, in ai::mcp, as `server` (rmcp server on the socket), `relay` (stdio to socket) and `agents` (registers `roci` in each agent's config).
- It serves `ai::tools` directly, so the webview hop and its 30 s and 45 s waits go.
- Write tools stay marked destructive and run with the caller's approval, as before.
- `api` exposes `run_mcp_relay()`; ffi exports it. In Phase 2 the Mac app runs it when launched with the `mcp` argument, so agent configs keep pointing at the app binary.

## Consequences
The socket path comes from `Paths`. Existing agent registrations keep working once the Mac app ships.
