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

# Composer v2: a focused bar (2026-12-09)

The bar grew to seven controls (+, model id, bulb, Tools, ring, mic, red dot). v2 follows Claude desktop's `+` and
Gemini's model menu: everything that goes with the message sits under `+`; thinking lives in the model menu. Mockup:
scratchpad `composer-mockups.html` (local only).

## The two bars (one `ChatComposer`, chosen by `widthClass`)

| Width | Leading | Trailing |
|---|---|---|
| `regular` (chat window) | `+` | model name ▾ · ring (warning / danger only) · mic · Send/Stop |
| `compact` (Ask panel from the floating action, Knowledge now, Meetings later) | `+` | model logo ▾ · Send/Stop |

- The end button is only Send or Stop, greyed while there is nothing to send. Record never takes its place.
- The page's context (the panel's document chip) stays the existing attachment chip above the text.

## The menus (the same content in both widths; native, so they may open past a narrow panel)

- **`+`:** the file kinds the model takes · Take Screenshot ▸ · Import Meeting ▸ (regular) | Record a Meeting / Stop
  Recording (regular) | **Tools ▸** "N of M on".
- **Tools ▸:** one list, every row the same shape whatever its source: the switch's check, the set's tile (symbol or
  the MCP server's logo), its name, a grey line "N tools" (or "N of M tools", or why it can't be used). Sets on first,
  then off, then those that can't be used; an MCP server with per-tool switches opens its tools (`All Tools`, each tool,
  "Writes"). After a divider: Ask Before Running MCP Tools · Manage Tools…
- **Model ▾** (the one `ModelMenu`, composer and every Default Models picker): leading rows (None, Off) and the chosen
  model on top; then one row per provider ▸ ("N models", or the step it needs) opening its models, the chosen one
  ticked, those needing setup greyed with their step; then the footer: **Thinking Level ▸** (only for models that think;
  each level with one line of meaning) and the context line, which opens the ring's facts. A locked chat greys the
  providers only. Rust's `group_choices` owns the layout: each provider group carries its ready and needs-setup models.

## Owners (one per layer; nothing new in Rust)

| Layer | Owns | Change |
|---|---|---|
| Rust (`get_chat_tools`, `group_choices`, `get_chat_usage`) | every fact: what's on, available and why not, counts, levels; models grouped per provider | `ChoiceGroup.needs_setup` replaces the one flat list |
| `UI` kit | `RoundButton` | a disabled look (greyed), so Send can sit disabled |
| `Features/Shared/ModelMenu` | the one model menu | an optional footer, empty for Settings' pickers |
| `Chat/Components` | `AddMenu` holds the + menu and places `ToolsMenu` as its submenu; `ToolsMenu` the one tools list; `ThinkingPicker` the Thinking Level submenu; `ContextRing` the facts; `ModelPicker` the chip | drawn from the existing view models |

## Decisions

- Ask Before Running stays MCP-only, as Rust has it; the label says so.
- No "More models" / recents: Rust has no recents, so the menu keeps its provider groups.
- No tools count on the bar.

## Order

1. Foundations: `RoundButton` disabled look; `ModelMenu` footer.
2. Menus: `ToolsMenu` as one list and a submenu; `ThinkingPicker` as a submenu; `AddMenu` gains Record, Dictate and Tools.
3. Bar: `ChatComposer` two widths; ring only at warning; Send/Stop only.
4. Build once, run the UI tests, check both widths in light and dark.

# Glyph consistency (2026-12-09)

Seen side by side: the + menu drew copper symbols on light tiles (the tile rendered to an image outside the window's
dark appearance), Settings dark tiles, the sidebar and palette bare line symbols; the palette showed two highlights
(hover and keyboard); the + menu listed five file kinds; recording was "Record a Meeting" in one place, "Start
Recording" in another.

| # | Fix | Owner |
|---|---|---|
| 1 | Native menus lead with line symbols: `MenuOption(systemImage:)`; `SymbolTile.menuImage` goes. Tiles stay in Settings rows; brand logos stay `LogoTile` | `UI` (`MenuOption`, `Glyph` rule) |
| 2 | One highlight in the palette: the pointer moves the selection, the row draws no hover of its own | `UI` (`Row(hovers:)`), Search |
| 3 | + menu: one "Upload Files…" whose picker takes every kind the model takes | Chat (`AddMenu`, `FilePick`) |
| 4 | One name: Start Recording / Stop Recording | Chat (`AddMenu`) |

## v3, 2026-12-17: tools in groups, models by name, the mic's models

Where this differs from v2 above, this holds.

- **Tools ▸:** Web Search · **Roci ▸** ("N of M on": Always Ready, then Loaded When Needed) · Connected Apps, Add MCP
  Server… · Ask Before Running MCP Tools · Manage Tools…
- **Model rows** carry the name only; what a model takes, gives and can do is the row's hover tip. A tip on the menu
  itself would replace every row's, so the menu's own sits on its label.
- **An answered chat** stays with its provider: that provider's models can be picked, the others are greyed under
  "This chat stays with X". A chat whose model or provider was removed reads "Choose a Model" or "No Model".
- **The mic:** a click dictates, a right click opens the speech-to-text models (`SpeechModelItems`, shared with Default
  Models). It is the one speech setting, so meetings use it too.
- **Asking:** whatever waits for the user (a to-do, a settings change, an MCP tool call) sits above the composer, one at
  a time with "N more waiting"; once answered, its card is in the reply, settings with Undo and Open.
