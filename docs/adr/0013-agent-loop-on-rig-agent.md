# 0013. The agent loop runs on rig-agent, with our rules as a hook

Status: accepted, 2026-12-02

## Context
The TS agent was one `streamText` call with a 10-tool-call limit and two per-step rules: step_guard (at the limit, or on a repeated call, the next step has tools off and an "answer now" message) and context_fit (history trimmed to 70% of the context window before each step). In Rig 0.47.1 the agent runtime is a separate crate, `rig-agent` 0.47.1 (`rig-core` holds the models). Its runner calls `AgentHook::on_completion_call` before every model call; the hook may return a `RequestPatch` for that turn only, with `tool_choice`, `active_tools`, `history` (replacing the turn's history) and `preamble`. `default_max_turns` caps the turns; `stream_prompt` streams text, reasoning and tool-call deltas.

## Decision
- `ai::agent::loop` uses rig-agent's runner and streaming, pinned `=0.47.1` like rig-core. We don't write our own step loop.
- step_guard and context_fit are one `AgentHook`. At each `on_completion_call` it counts the tool calls so far and checks for a repeat; on a hit it returns `tool_choice: None` and the history with the "answer now" message appended. Otherwise it returns the history trimmed by context_fit.
- The turn cap is `default_max_turns` = the tool-call limit + 1, as before.
- `on_tool_call` is the hook's dispatch event (`on_dispatch`); citations and extras run after the run settles.

## Consequences
rig-agent joins rig-core and rig-rmcp as a pinned dependency of crates/ai. If a later Rig removes these hooks, this ADR is replaced by our own loop.
