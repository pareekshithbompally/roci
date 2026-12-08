# Composer: the old app's tools, + menu and context ring, native

Goal: bring back what the old composer had (legacy/web/src/features/chat), Rust owning the data and rules, Swift drawing
it natively in the old app's spirit. Found by reading both apps side by side (2026-12-09).

## The delta

| Area | Old app | New app today | Rust today |
|---|---|---|---|
| Tools menu | "Tools" menu in the toolbar: Built-in (Web search "via provider", Image generation "via model", Charts & tables, Meetings & chats as one switch), MCP servers as submenus ("N of M on", All tools, one switch per tool, "Writes" mark), "Ask before running MCP tools", Manage MCP servers…; an info row when the model can't use tools; switches are global | Missing | Choices and writes exist (`read_tool_choices`, `SetChatTool`, `SetMcpTool`, `McpChange`); availability (web search per model, tool counts, token cost, MCP tool keys) is Rust-only, not exposed |
| + menu | Native menu: Images / PDFs / Text files / Audio (only kinds the model takes), Import Meeting ▸ Audio / Transcript, Take Screenshot ▸ Full Screen / each window (when the model takes images) | One "Add files" button, any file type | `import_meeting` exposed but unused; accepted file kinds live in legacy config, not Rust |
| Attachments | Thumbnail with full-size viewer; per document "Search" or "Send whole · N tokens" | Name chip with remove; `sendWhole` always false | `send_whole` crosses and works; a document's token count isn't exposed |
| Context ring | 20 pt ring in the toolbar (after Thinking): % of the window used, muted / warning from 80% / danger from 95%; popover with used/total, conversation, last reply, tools per message, room left, cost so far | Missing | Saved per reply (`metadata.context`) but dropped by `read_message`; window from `find_context_tokens`; cost from `calculate_cost` — none exposed |
| `@` meetings, `/` prompts | `@` opens a meeting picker (chips above the field); `/` opens saved prompts | Missing (the hint still says "Type @") | Both supported (`mentioned_meeting_ids`, `listItems`, saved prompts) |

## Plan

| # | Rust (owns the data and rules) | Swift (draws it) |
|---|---|---|
| 1 | `get_chat_tools(model)`: one catalog with what's on, what's available and why not (web search per model, image model, model takes tools), the built-in group's tools, each MCP server and tool (key, destructive, on, tokens), total on and tokens, and "ask before running" | `ToolsMenu` in the composer toolbar: native `Menu` with sections and `Toggle`s, MCP servers as submenus; writes through the existing changes |
| 2 | `ChatMessageView.context` read from `metadata.context`, and `get_chat_usage(chat)`: used, window, room left, level (normal / warning / danger at 80% / 95%), tools per message, cost so far and unpriced replies | `ContextRing` (the existing `ProgressRing`) in the toolbar, tinted by level, with a native popover of the figures; hidden until a reply has measured its context |
| 3 | `get_attach_options(model)`: the attachable kinds and their file types (moved from legacy config), "can look up documents", the attachment cap; a document's token count | + `Menu`: one item per kind, Import Meeting ▸, Take Screenshot ▸ (ScreenCaptureKit is the OS's, so Swift); thumbnail chip with a viewer; the Search / Send whole menu |
| 4 | Nothing new | `@` meeting picker with chips; `/` saved-prompt picker; the hint wording kept true |

Order: 1 (tools), 2 (context ring), 3 (+ menu and attachments), 4 (pickers). Each batch: Rust and FFI first, Swift
after, independent audit before its commit, the committed tree built from a scratch export.

## To confirm with the owner

- Meetings & chats: one switch (the old Mac menu), not a list of its tools (the old popover).
- Screenshots: full screen and per window, as the old app.
