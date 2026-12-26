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

## Amendment, 2026-12-16: the tools and system prompt are cached across chats
- Measured in the usage log: two chats started two minutes apart on one model shared nothing (6,631 tokens written
  again), because providers that cache by marker keep only the end of a conversation.
- Each request now marks the end of its system prompt (`CachePoint::System`; Anthropic, and OpenAI from GPT-5.6).
  OpenAI's system prompt goes as a message, as its `instructions` field can't carry the marker.
- What comes before the conversation changes only when the user changes it: the prompt says whether any meeting is
  recorded, never how many, and apps and their tools come in name order.
- One builder (`build_reply_prompt`) makes the prompt for the reply and for Full System Prompt.
- Still one miss each: finding a connected app's tool, saving a memory, changing Personalization.

## Amendment, 2026-12-17: the app's occasional tools are deferred too

- Always ready: `find`, `read`, `suggest_todo`, `suggest_memory`, `show`, `tool_search`, and web search. Most chats use
  them, so the cached prefix holds.
- Loaded when needed, through `tool_search`: `roci_settings`, `generate_image`, `generate_audio`, `apple_notes`,
  `apple_calendar`. Each says so itself (`AgentTool::deferred`); the Tools menu shows the same two groups.
- `roci_settings` is one tool for every setting (read a section, suggest changes), not one per setting. It only
  proposes: the user approves on a card. It never reads or sets API keys, trusts a server, stops tools from asking,
  shortens how long things are kept or grants permissions, and outside agents don't get it.

## Amendment, 2026-12-21: the tools' new names (ADR 0033)

- Always ready: `roci_knowledge` (was `find` and `read`), `roci_todo`, `roci_memory`, `roci_chart`, `tool_search`, and
  web search.
- Loaded when needed, through `tool_search`: `roci_settings`, `roci_image`, `roci_audio`, `apple_notes`,
  `apple_calendar`.
- Nothing else changes: which group a tool is in, how a found tool stays for the chat, and what is cached.

## Amendment, 2026-12-21: `roci_artifact` is always ready (ADR 0034)

- The model has to think of an artifact unasked, as it does of a chart, so the tool is sent with every message.

## Amendment, 2026-12-24: `tool_search` answers with names

- The found tools' definitions go with the next request, so the result only names them: sending them in it as well paid
  for each twice, for the rest of the chat.
- It ranks with the tools' shared `rank_by_words`, which leaves short words out: "an" matched nearly every tool.

## Amendment, 2026-12-25: `roci_people` is loaded when needed

- It changes a card of a person, organization or project, which few chats do. It follows the Meetings & Chats switch, and a routine's run never gets it.

## Amendment, 2026-12-26: a few connected tools are sent whole

- Seen in voice chats: small models said they can't search the web, with Exa connected. The prompt named only "Exa", and
  its tools waited behind `tool_search`.
- Fewer than ten connected tools in a reply are sent whole; from ten on, all of them wait. Anthropic's guide says the same:
  plain tool calling fits fewer than 10 tools, tool search 10 or more.
- When they wait, the prompt names each app with its tools' names, as Claude Code lists deferred tools by name.
