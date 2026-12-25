# 0033. One rule for tool names

Status: accepted, 2026-12-21.

## Context
The chat's tools were named three ways: by verb (`find`, `read`, `show`), by verb and thing (`suggest_todo`, `generate_image`) and by app and thing (`roci_settings`, `apple_notes`). Actions had the same spread: add, save, forget, suggest. Nothing was written down, so each new tool picked its own shape.

## Decision
1. A tool is named for the thing it works on: `roci_<thing>` for the app's own, `apple_<thing>` for Apple's apps.
2. The verb is the `action` argument, from one list: `find`, `read`, `create`, `update`, `delete`. A job none of them names has its own: `combine` (two cards into one), `run` (a routine, now).
3. A tool with one job has no `action`.
4. Approval is said in the description, never in the name.
5. `roci_knowledge` finds and reads across everything the user has in the app; the other tools change one kind.
6. `tool_search` is the one exception: it is about the tools themselves.
7. Only the name string carries the app's name. A tool's file and type are named for the thing alone.

| Was | Is | `action` | File in `crates/ai/src/tools/` | Type |
|---|---|---|---|---|
| `find`, `read` | `roci_knowledge` | `find`, `read` | `knowledge.rs`, `knowledge/find.rs`, `knowledge/read.rs` | `KnowledgeTool` |
| `suggest_todo` | `roci_todo` | `create`, `update`, `delete` | `todo.rs` | `TodoTool` |
| `suggest_memory` | `roci_memory` | `create`, `delete` | `memory.rs` | `MemoryTool` |
| new (2026-12-25) | `roci_people` | `create`, `update`, `combine`, `link`, `remove`, up to 20 in `changes` | `people.rs`, `people/change.rs` | `PeopleTool` |
| `roci_settings` | same | `read`, `update` | `settings.rs` | `SettingsTool` |
| `show` | `roci_chart` | none | `chart.rs` | `ChartTool` |
| `generate_image` | `roci_image` | none | `image.rs` | `ImageTool` |
| `generate_audio` | `roci_audio` | none | `audio.rs` | `AudioTool` |
| `apple_notes`, `apple_calendar`, `tool_search` | same | same | same | same |

- This is the one exception to "The app name" in `docs/conventions.md`: a model reads the name string beside other apps' tools, so it says whose tool it is. `roci_settings` shipped that way already. Files, types, functions and comments still never carry the name.
- `find` and `read` are one tool because they are one job in two steps, over the same six sources with the same ids. Each action keeps its own arguments, checks and result limit.
- Saved chats are rewritten in place (schema v29), not mapped when read: a map would keep every old name in code for good. Each of our own tool parts in `chat_messages.data` takes the new name, action and scope; a part with a `server` is a connected app's and is left; a message that can't be read is left as it is. `tool_calls` is filled again from the rewritten messages.

## Consequences
- A new tool has one shape to follow, and one constant holds its name (`KNOWLEDGE_TOOL`, `TODO_TOOL`, …).
- The app's MCP server serves `roci_knowledge` and `roci_todo`; an outside agent that called `find`, `read` or `suggest_todo` by name calls the new ones.
- Before a call's arguments arrive the app knows only the tool, so `roci_knowledge` shows "Looking up…" where it showed "Searching…" or "Reading…".
- v29 is one-way, like every upgrade.
