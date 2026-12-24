# Parity: the old app against the new Mac app

The checklist for Phase 2. One row per feature, behavior, setting, shortcut and state
of the old app (`legacy/web/src`, `legacy/swift`), inventoried 2026-12-03. Parity means the same features and behavior,
not the old layout: each screen is designed fresh in the macOS idiom. Old UI text is quoted as it was; the new app
takes the app's name from its bundle.

**New location** is where the feature lands: `Features/<Feature>` (app/Sources/Features), `UI`, `Client`,
`macos/App`, `macos/Platform/<Area>`, or `core` when the behavior already lives in the Rust backend and the app only
shows it.

**Status:** `todo`, `done` (built and checked in the app; the Settings rows on 2026-12-05 against light and dark
screenshots of each pane, `app/Tests/FeaturesTests/SettingsScreenshots.swift`), or `deferred (ADR nnnn)`. A row is closed only as done or
deferred with an ADR.

Rows for iPhone or iPad only are deferred to iOS (ADR 0021); MCP Apps screens are deferred (ADR 0005).

## App shell & layout

| # | Old feature | New location | Status |
|---|---|---|---|
| P001 | Main window: resizable left sidebar (drag right edge, col-resize cursor), content area | macos/App + Features/Shell | todo |
| P002 | Sidebar collapse/expand toggle button (PanelLeft) in sidebar header | macos/App + Features/Shell | todo |
| P003 | When the sidebar is collapsed: floating New chat and Toggle sidebar buttons beside the traffic lights | macos/App + Features/Shell | todo |
| P004 | Activity count badge (caps at "9+") on the collapsed-sidebar toggle | macos/App + Features/Shell | todo |
| P005 | Narrow window: sidebar becomes a slide-over drawer, which closes after a selection | macos/App + Features/Shell | todo |
| P006 | Back capsule (‹ ›) to return to a previous place (return point) | macos/App + Features/Shell | todo |
| P007 | Sidebar header: app mark + name row that starts a new chat | macos/App + Features/Shell | todo |
| P008 | Sidebar New chat (pen) button, hidden while in Settings | macos/App + Features/Shell | todo |
| P009 | Sidebar Search row with ⌘K keycaps (opens the command palette) | macos/App + Features/Shell | todo |
| P010 | Sidebar destinations: To-dos, Upcoming (only when the calendar integration is on), Knowledge, Gallery, Dictations | macos/App + Features/Shell | todo |
| P011 | Sidebar "Recents" list of chats and meetings with paging (load more on scroll) | macos/App + Features/Shell | todo |
| P012 | Selected chat or meeting highlighted only while it is on screen; scrolled into view when the selection changes | macos/App + Features/Shell | todo |
| P013 | Scroll fades at the sidebar list edges | macos/App + Features/Shell | todo |
| P014 | Activity tray at the sidebar foot while work runs | macos/App + Features/Shell | todo |
| P015 | Settings row pinned at the sidebar foot | macos/App + Features/Shell | todo |
| P016 | In Settings, the sidebar shows "Back to App" (esc keycap) and the grouped settings nav in place of the destinations | macos/App + Features/Shell | todo |
| P017 | Startup splash that fades once settings load (respects Reduce Motion) | macos/App + Features/Shell | todo |
| P018 | Top-level error boundary: "Something went wrong" with message and stack | macos/App + Features/Shell | todo |
| P019 | Settings load failure screen with a Retry button (LoadErrorView) | macos/App + Features/Shell | todo |
| P020 | Toasts (top-right) | macos/App + Features/Shell | todo |
| P021 | One app-wide confirm dialog (Cancel / confirm; danger tone; Esc cancels; clicking outside does not dismiss) | macos/App + Features/Shell | todo |
| P022 | Reduce Motion turns animations into instant changes | macos/App + Features/Shell | todo |
| P023 | Haptics follow the General › Haptics setting | macos/App + Features/Shell | todo |
| P024 | Reader window mode: a separate window that shows only the Knowledge reader | macos/App + Features/Shell | todo |
| P025 | iPhone shell: top bar (sidebar button, model picker, New chat) with the sidebar revealed by sliding the view | — | deferred (ADR 0021: iOS) |
| P026 | iPhone: Settings presented full screen with ‹ back | — | deferred (ADR 0021: iOS) |
| P027 | Meeting chat panel host (one "+" create host for to-do and chat) | macos/App + Features/Shell | todo |
| P028 | Quitting or closing the window while recording prompts Stop or Cancel | macos/App + Features/Shell | done (v2.0.2: quit asks; closing the window keeps recording, the menu bar item controls it) |
| P029 | Permission checklist opens when macOS refuses to start a recording | macos/App + Features/Shell | todo |

## Menu bar (tray) actions

| # | Old feature | New location | Status |
|---|---|---|---|
| P030 | Show Roci | macos/Platform/MenuBar | done (v2.0.2) |
| P031 | Start / Stop / Pause / Resume recording | macos/Platform/MenuBar | done (v2.0.2) |
| P032 | Speech Model submenu: pick a downloaded model; warning toast when the model isn't ready | macos/Platform/MenuBar | todo |
| P033 | Manage Models (opens Settings › Providers › On this device) | macos/Platform/MenuBar | todo |
| P034 | Manage Agents (opens Settings › Integrations) | macos/Platform/MenuBar | todo |
| P035 | Settings, New Chat, Search | macos/Platform/MenuBar | partial (v2.0.2: Settings; New Chat and Search are in the app menu) |
| P036 | Check for Updates | macos/Platform/MenuBar | done (v2.0.2: Sparkle) |
| P037 | Quit (asks first when a recording is running) | macos/Platform/MenuBar | done (v2.0.2) |
| P038 | Menu shows background jobs and recent meetings | macos/Platform/MenuBar | todo |
| P039 | To-do reminder "View Meeting" action opens that meeting | macos/Platform/MenuBar | todo |

## Shortcuts

| # | Old feature | New location | Status |
|---|---|---|---|
| P040 | ⌘K toggles search / command palette | macos/App (Commands) + Platform/Shortcuts | todo |
| P041 | ⌘L jumps to the chat composer (goes to a composer if none is on screen; uses the meeting chat when a meeting is selected) | macos/App (Commands) + Platform/Shortcuts | todo |
| P042 | ⌘N starts a new chat | macos/App (Commands) + Platform/Shortcuts | todo |
| P043 | ⌘, opens Settings | macos/App (Commands) + Platform/Shortcuts | todo |
| P044 | Esc leaves Settings (ignored when focus is in a field, dialog, menu or list) | macos/App (Commands) + Platform/Shortcuts | todo |
| P045 | Global ⌥⇧R starts or stops recording | macos/App (Commands) + Platform/Shortcuts | todo |
| P046 | Global ⌥⇧A shows Roci | macos/App (Commands) + Platform/Shortcuts | todo |
| P047 | Global ⌥⇧N starts a new chat | macos/App (Commands) + Platform/Shortcuts | todo |
| P048 | Global ⌥⇧, opens Settings | macos/App (Commands) + Platform/Shortcuts | todo |
| P049 | Composer: Enter sends, Shift+Enter inserts a newline (on iPhone, Return is a newline) | macos/App (Commands) + Platform/Shortcuts | todo |
| P050 | Audio player: Space play/pause, ←/→ seek, ↑/↓ volume (while focus is in the player) | macos/App (Commands) + Platform/Shortcuts | todo |
| P051 | Palette: ↑↓ navigate, ↩ select, ⌫ back (empty query), Esc clears text, then goes back a level, then closes | macos/App (Commands) + Platform/Shortcuts | todo |
| P052 | Rename dialog: Enter saves | macos/App (Commands) + Platform/Shortcuts | todo |

## Command palette / search

| # | Old feature | New location | Status |
|---|---|---|---|
| P053 | ⌘K palette dialog with placeholder "Search meetings and chats, or type a command…" | Features/Search | todo |
| P054 | With an empty query: Recent chats and meetings group | Features/Search | todo |
| P055 | Action: New Chat (with ⌘N keycaps) | Features/Search | todo |
| P056 | Action: Start / Stop Recording (with ⌥⇧R keycaps) | Features/Search | todo |
| P057 | "Go to" group: each destination (To-dos, Upcoming, Knowledge, Gallery, Dictations) | Features/Search | todo |
| P058 | Toggle Theme (dark/light) | Features/Search | todo |
| P059 | Settings › drills into a list of sections; each section is also findable from the root once you type | Features/Search | todo |
| P060 | While typing: meeting and chat results (full-text index) lead, then matching commands | Features/Search | todo |
| P061 | Result row: icon, title with matched words in bold, date, matched excerpt, meeting status pill | Features/Search | todo |
| P062 | "Show All N" / "Show All" per result kind, drills into all results for that kind | Features/Search | todo |
| P063 | Breadcrumb for the drilled level; footer key hints; result count | Features/Search | todo |
| P064 | Fuzzy ranking (prefix > word-start > substring > scattered letters) | Features/Search | todo |
| P065 | Empty states: "Searching…", "No results for "x"", "Search is unavailable: titles only" | Features/Search | todo |
| P066 | iPhone full-screen search screen with Cancel, a hint, and "no results" empty states | — | deferred (ADR 0021: iOS) |

## Home / idle

| # | Old feature | New location | Status |
|---|---|---|---|
| P067 | Idle landing: app mark, random greeting, animated copper glow, centered composer | Features/Chat (Home) | todo |
| P068 | Composer glides from the landing page to the chat bottom on first send | Features/Chat (Home) | todo |
| P069 | Red record dot in the composer starts a meeting recording when the draft is empty | Features/Chat (Home) | todo |
| P070 | Record pill (clock and Stop) under the composer while a recording runs | Features/Chat (Home) | todo |
| P071 | Composer disabled until a provider is configured; "Finish setup" link to providers or default models | Features/Chat (Home) | todo |
| P072 | Chat model download progress ring, or a Resume button for a stopped download | Features/Chat (Home) | todo |
| P073 | Home view switches between Idle, Chat, meeting Results and the Recording screen | Features/Chat (Home) | todo |

## Meeting results (home)

| # | Old feature | New location | Status |
|---|---|---|---|
| P074 | Header: source icon (Hex or Roci), truncated title with a tooltip | Features/Meetings | todo |
| P075 | Meta line: category badges, date/time, duration | Features/Meetings | todo |
| P076 | Calendar meta: scheduled time, participant count (hover shows names), Join Meeting link | Features/Meetings | todo |
| P077 | Phase notice callout with an action (Transcribe, Summarize, Retry), or "Set up AI" | Features/Meetings | todo |
| P078 | Busy status badge while the meeting is being processed | Features/Meetings | todo |
| P079 | Tabs: Summary, Transcript, To-dos, Related (Related on desktop only) | Features/Meetings | todo |
| P080 | Summary tab ("writing" placeholder while summarizing or transcribing) | Features/Meetings | todo |
| P081 | Transcript tab: transcript beside notes, with AI bullets in the notes | Features/Meetings | todo |
| P082 | Related tab: knowledge graph around the meeting, plus "also discussed in" meetings | Features/Meetings | todo |
| P083 | Recording audio player (or a "removed audio" notice) | Features/Meetings | todo |
| P084 | Item actions: ✦ Ask (opens meeting chat), To-do, Note | Features/Meetings | todo |
| P085 | ⋯ menu: Rename, Details, Re-transcribe, Copy ▸ (Summary / Transcript), Download ▸, Show in Finder | Features/Meetings | partial (v2.0.2: Copy, Export, Show in Finder; no Details sheet) |
| P086 | Download formats: current tab as TXT, MD or HTML; whole meeting as MD or JSON (save panel) | Features/Meetings | partial (v2.0.2: whole meeting as Markdown, plain text or JSON; no HTML) |
| P087 | Meeting Details sheet: Recording (recorded at, length, source, file size + Finder), Transcript (words, speakers, model, cost), Summary (model, cost, tokens) | Features/Meetings | todo |
| P088 | Rename meeting dialog | Features/Meetings | todo |
| P089 | iPhone: notes as a "Your Notes" section with Edit; one-page scroll | — | deferred (ADR 0021: iOS) |

## Chat: composer

| # | Old feature | New location | Status |
|---|---|---|---|
| P090 | Auto-growing textarea (max height), spell check and autocorrect on | Features/Chat/Components (Composer) | todo |
| P091 | Rotating placeholder hints ("Type @ to add meeting context", "Press ⌘L…") | Features/Chat/Components (Composer) | todo |
| P092 | End button changes in place: Stop (while a reply streams), Record (empty draft), Send | Features/Chat/Components (Composer) | todo |
| P093 | @-mention meeting picker (after a space or at line start): search, multi-select with checkmarks, relative dates | Features/Chat/Components (Composer) | todo |
| P094 | Selected meetings shown as removable context chips | Features/Chat/Components (Composer) | todo |
| P095 | "/" at line start opens the saved-prompts menu (searchable); choosing one replaces the "/" | Features/Chat/Components (Composer) | todo |
| P096 | + menu: attach Images, PDFs, Text files, Audio (only the types the model accepts) | Features/Chat/Components (Composer) | todo |
| P097 | + menu: Import meeting submenu | Features/Chat/Components (Composer) | todo |
| P098 | + menu: Take Screenshot ▸ Full Screen or an app's front window, by its icon and name | Features/Chat/Components (AddMenu) | done |
| P099 | Attachment strip: thumbnail or file icon, name, remove ✕, image opens in a viewer | Features/Chat/Components (Composer) | todo |
| P100 | Per-document "How it's sent" menu: Search (default) / Send whole · N tokens | Features/Chat/Components (Composer) | todo |
| P101 | Max 10 attachments; "attach failed" toast | Features/Chat/Components (Composer) | todo |
| P102 | Model picker (native menu on Mac: icons, facts line, check, "Needs setup" group, loaded dot) | Features/Chat/Components (Composer) | todo |
| P103 | After the first reply a chat stays with its provider; any of that provider's models can be picked | Features/Chat/Components (ModelPicker) | done |
| P104 | Thinking level menu: Default / Off / Low / Medium / High / Max (shown only when the model reasons) | Features/Chat/Components (Composer) | todo |
| P105 | Tools picker (see the Chat tools section) | Features/Chat/Components (Composer) | todo |
| P106 | Context ring: context usage %, tools' token share, chat cost breakdown | Features/Chat/Components (Composer) | todo |
| P107 | Narrow composer shows icons only | Features/Chat/Components (Composer) | dropped (the composer is the same at every width) |
| P108 | iPhone + sheet: tiles for Record, attach types, imports; Chat rows for Context, Thinking, Web search, Image gen, Charts, tool groups | — | deferred (ADR 0021: iOS) |

## Chat: conversation & messages

| # | Old feature | New location | Status |
|---|---|---|---|
| P109 | Empty chat state "Start a conversation..." | Features/Chat | todo |
| P110 | Loading pane while a chat loads from disk | Features/Chat | todo |
| P111 | Opening a chat lands at its end; does not auto-follow streaming; "Scroll to bottom" button | Features/Chat | todo |
| P112 | User bubble with meeting chips ("removed" when the meeting was deleted) and attachments | Features/Chat | todo |
| P113 | Right-click / long-press on a user message → Copy | Features/Chat | todo |
| P114 | Assistant header: model icon (animated while working), "Provider · Model" | Features/Chat | todo |
| P115 | Pre-stream status label with progress % and seconds left (model load, reading prompt) | Features/Chat | todo |
| P116 | Streaming markdown (GFM, code blocks, KaTeX math, Mermaid diagrams) | Features/Chat | todo |
| P117 | Reasoning block: shimmering "Thinking…" with a rolling window, folded once done; local tokens · time · tok/s | Features/Chat | todo |
| P118 | Activity run: several steps fold into "Thought · Used N tools" with failed count or total time | Features/Chat | todo |
| P119 | Tool-call row: glyph or MCP server icon, verb + detail title, duration, Failed badge; expands to Output + Parameters | Features/Chat | todo |
| P120 | Tool kinds titled and iconed: find meetings/chats/to-dos/memories/knowledge/documents (search or list), read meeting/chat/document/entity, suggest to-do add/update/delete, suggest memory save/forget, show chart/stats/table, tool search, web search (OpenAI, Google, Anthropic, browser) | Features/Chat | todo |
| P121 | Meeting-find results listed as meeting rows inside the tool card | Features/Chat | todo |
| P122 | Hide tool activity when General › Tool Activity is off | Features/Chat | todo |
| P123 | Tool views after a tool row: image, chart, stats, table, MCP App iframe | Features/Chat (tool views; MCP App part: ADR 0005) | todo |
| P124 | MCP App screen: sandboxed iframe, theme sync, may call its own server's tools, open links (with confirm), send a message | — | deferred (ADR 0005) |
| P125 | Media in messages: image viewer, PDF viewer, audio player, video player, document opens in its default app, removed-file notice | Features/Chat | todo |
| P126 | "Keep in Knowledge" on an attached document | Features/Chat | todo |
| P127 | Error reply callout with expandable raw details | Features/Chat | todo |
| P128 | Offline error reported as offline; "[Stopped]" when stopped before any output | Features/Chat | todo |
| P129 | No-model notice reply, or "locked model gone" notice | Features/Chat | todo |
| P130 | Action bar: Copy (✓ Copied feedback) | Features/Chat | todo |
| P131 | Read aloud / Stop reading, with the spoken chunk highlighted | Features/Chat | todo |
| P132 | Save speech (saved to Gallery › Audio) | Features/Chat | todo |
| P133 | ⋯ reply details popover: model, timestamp, speed tok/s, tokens in/out, cost | Features/Chat | todo |
| P134 | Follow-up suggestions (last message only) as clickable rows that send | Features/Chat | todo |
| P135 | Suggestions / Sources tabs; "N Meetings" and "N Web Search" buttons | Features/Chat | todo |
| P136 | Sources list: meeting rows and web rows (favicon, site), "+N more"; earlier-chat rows too (ADR 0028) | Features/Chat | todo |
| P137 | Document citation pills "name · p. N" open the Knowledge reader at that page | Features/Chat | todo |
| P138 | Inline source links as site pills; links open in the browser; unsafe links shown as plain text | Features/Chat | todo |
| P139 | Markdown table: Copy (MD/CSV/TSV), Save (CSV/MD), Expand to full dialog | Features/Chat | todo |
| P140 | Meeting citation drawer: list mode, then detail with Transcript (excerpt highlighted) and Summary tabs, "View full meeting" | Features/Chat | todo |
| P141 | Web sources drawer: count, rows open in the browser | Features/Chat | todo |
| P142 | Stop generation keeps the partial reply | Features/Chat | todo |
| P143 | Auto title generation for new chats (toggle; a user rename wins) | Features/Chat | todo |
| P144 | Draft title from the first words or the attachment name | Features/Chat | todo |
| P145 | "Reply ready" notification while in the background | Features/Chat | todo |
| P146 | Rename and delete chat (store actions) | Features/Chat | todo |
| P147 | Start a chat about a document (attached, Search mode) | Features/Chat | todo |
| P148 | Meeting context injected; a recording meeting's live transcript included | Features/Chat | todo |

## Chat: tools & approvals

| # | Old feature | New location | Status |
|---|---|---|---|
| P149 | Tools button with the number of tools on and a globe when web search is on | Features/Chat/Components (Tools, Approvals) | todo |
| P150 | Web search toggle ("via provider" / "Not available for this model") | Features/Chat/Components (Tools, Approvals) | todo |
| P151 | Image generation toggle, or "Choose an image model" (opens Default Models) | Features/Chat/Components (Tools, Approvals) | todo |
| P152 | Charts & tables (result views) toggle | Features/Chat/Components (Tools, Approvals) | todo |
| P153 | Built-in meeting tools group toggle with a per-tool flyout | Features/Chat/Components (Tools, Approvals) | todo |
| P154 | MCP servers: per-server All tools switch, per-tool switches, "writes" warning, n/m count, Connect, Connecting…, No tools | Features/Chat/Components (Tools, Approvals) | todo |
| P155 | "Add MCP server…" / "No connected servers" / "Manage MCP servers…" | Features/Chat/Components (Tools, Approvals) | todo |
| P156 | "Ask before running MCP tools" toggle | Features/Chat/Components (Tools, Approvals) | todo |
| P157 | "Model can't use tools" notice | Features/Chat/Components (Tools, Approvals) | todo |
| P158 | MCP tool approval banner: "Allow server to run tool?", args preview, Deny / Allow once / Always allow server, "N more waiting" | Features/Chat/Components (Tools, Approvals) | todo |
| P159 | To-do proposal card: Confirm (all) / Cancel, per-item Edit and ✕, verbs (done, reopen, update, delete), states (saving, saved, error) | Features/Chat/Components (Tools, Approvals) | todo |
| P160 | Edit proposed to-do dialog: text, due date + time, reminder date + time, owner | Features/Chat/Components (Tools, Approvals) | todo |
| P161 | Memory proposal card: Save / Not Now, edit text, update "old → new", forget, about-entity detail | Features/Chat/Components (Tools, Approvals) | todo |

## Chat: voice input

| # | Old feature | New location | Status |
|---|---|---|---|
| P162 | Mic button (shown when a speech model is ready; disabled while recording on iPhone) | Features/Chat/Components (Voice) | todo |
| P163 | Voice pill: live transcript (committed and tentative words), Horizon waveform line, ✕ cancel, clock, Stop (words go into the box), Send | Features/Chat/Voice, Components/ChatComposer | done |
| P164 | Endings: "Transcribing…", "Couldn't transcribe", "Didn't catch anything", "Live text stopped" note | Features/Chat/Components (Voice) | todo |
| P165 | Live transcript scroll-back that resumes following the newest words | Features/Chat/Components (Voice) | todo |
| P166 | Haptic tap when the words land | Features/Chat/Components (Voice) | todo |

## Meeting chat

| # | Old feature | New location | Status |
|---|---|---|---|
| P167 | Corner panel chat about a meeting ("Ask about this meeting…") | Features/Meetings (chat inspector) | todo |
| P168 | New chat button in the panel; Expand to the full chat view | Features/Meetings (chat inspector) | todo |
| P169 | Thinking set to Off by default while that meeting records | Features/Meetings (chat inspector) | todo |

## Settings shell

| # | Old feature | New location | Status |
|---|---|---|---|
| P170 | Nav groups AI (Providers, Default Models, Personalization, MCP Servers), Data (Storage, Analytics), App (General, Notifications, Integrations, Shortcuts, About) | Features/Settings | done |
| P171 | Pane header: icon, title, description; toolbar with back/forward for drilled pages | Features/Settings | done |
| P172 | Changes save as you edit (no Save button) | Features/Settings | done |
| P173 | Form sheets ignore outside clicks, have Save/Done and a dirty state | Features/Settings | done |
| P174 | Secret field: hidden by default, show and copy buttons | Features/Settings | todo |

## Settings › General

| # | Old feature | New location | Status |
|---|---|---|---|
| P175 | Theme: Light / Dark / System (segmented) | Features/Settings (General) | done |
| P176 | `showModelAvatars` Model Icons (switch) | Features/Settings (General) | done |
| P177 | `hideToolCalls` Tool Activity (switch, inverted) | Features/Settings (General) | done |
| P178 | `haptics` Haptics (switch, haptic devices only) | Features/Settings (General) | todo |
| P179 | `jobProcessing` {mode, maxConcurrent} Imports › Audio processing (picker: one at a time, or N at once) | Features/Settings (General) | done |
| P180 | `defaultAudioSource` Capture › Input Source (picker: System + Microphone / System Audio / Microphone) | Features/Settings (General) | done |
| P181 | `liveTranscription` + `autoTranscribe` Transcribe (picker: While Recording / After Recording / Only When I Ask) | Features/Settings (General) | done |

## Settings › Providers

| # | Old feature | New location | Status |
|---|---|---|---|
| P182 | List: On this device, cloud providers with status (On / Needs key / Can't connect / Off), OpenAI-compatible servers | Features/Settings (Providers) | done |
| P183 | Provider page: enable switch | Features/Settings (Providers) | done |
| P184 | Connection: base URL field, API key (secret) field, help footer with links | Features/Settings (Providers) | done (D10: cloud endpoints are fixed; servers keep a base URL) |
| P185 | Status row (Not set up, Not tested, Checking, Connected · N models · tested X ago, Failed) | Features/Settings (Providers) | done |
| P186 | Test Connection button | Features/Settings (Providers) | done |
| P187 | Models list with chips; Add model (searchable list, or add a typed name); Browse models link | Features/Settings (Providers) | done |
| P188 | Model ⋯ menu: Rename… (clearable), capability corrections (Vision, Audio, Video, PDF, Tool calling, Thinking), Remove Model… (confirm) | Features/Settings (Providers) | done |
| P189 | `server_app` Server app picker for servers on unknown ports (or "Other") | Features/Settings (Providers) | done |
| P190 | Servers: rows with "N models / Not running", Add Server dialog (address, probes the server first), Rescan | Features/Settings (Providers) | done |
| P191 | On this device: Apple Intelligence row, system voices row | Features/Settings (Providers) | done |
| P192 | On this device downloads by kind (Chat, Transcription, Speech, Search): size, Download / ■ % cancel / Delete | Features/Settings (Providers) | done |
| P193 | `modelDirectory` Model directory: Choose…, Reset | Features/Settings (Providers) | done |
| P194 | `modelIdleMinutes` Free unused models after (1 / 2 / 5 / 15 min / Never) | Features/Settings (Providers) | done |
| P195 | `onDeviceEngine.memoryMarginMib` Memory to Keep Free (512 MB to 4 GB) | Features/Settings (Providers) | done |
| P196 | `onDeviceEngine.cacheRamMib` Prompt Cache (Off to 8 GB per model) | Features/Settings (Providers) | done |
| P197 | `onDeviceEngine.modelsMax` Models at Once (One / Two / Three / As Many as Fit) | Features/Settings (Providers) | done |
| P198 | On-Device Engine Restart row (enabled when changes are pending) | Features/Settings (Providers) | done |
| P199 | Crash boundary with error details and Retry | Features/Settings (Providers) | todo |

## Settings › Default Models

| # | Old feature | New location | Status |
|---|---|---|---|
| P200 | Provider default sets (In Use); page lists each job's model, then Use … Defaults / Download and Use | Features/Settings (Default Models) | done |
| P201 | `chatModel` Chat model (model menu) | Features/Settings (Default Models) | done |
| P202 | `chatTitles` Titles (switch) | Features/Settings (Default Models) | done |
| P203 | `followUps` Follow-ups (switch) | Features/Settings (Default Models) | done |
| P204 | `transcriptionProvider` / `transcriptionModel` Speech recognition (menu; rows show Download, Allow access, Live mark) | Features/Settings (Default Models) | done |
| P205 | `readAloudEngine` Read aloud engine (system / local / cloud voices) | Features/Settings (Default Models) | done |
| P206 | `readAloudVoice` Voice picker with a Play sample button | Features/Settings (Default Models) | done |
| P207 | `imageProvider` / `imageModel` Image generation (menu with Off) | Features/Settings (Default Models) | done |
| P208 | `analyzeModel` Summaries model | Features/Settings (Default Models) | done |
| P209 | Meeting search embedding model: name, or a Download button | Features/Settings (Default Models) | done |
| P210 | Choosing a model that needs setup runs its step (download or allow) | Features/Settings (Default Models) | done |

## Settings › Personalization

| # | Old feature | New location | Status |
|---|---|---|---|
| P211 | Landing list: Prompts, Saved Prompts, Memory, Speech & Vocabulary (with count), Model Tuning | Features/Settings (Personalization) | done |
| P212 | About You: Name (field), About (multiline field) | Features/Settings (You: the user's own card) | done |
| P213 | Responses: Length (Brief / Balanced / Detailed), Tone (Default / Direct / Friendly / Formal), Format (Prose / Automatic / Structured); disabled when Chat Answer Style is edited | Features/Settings (Personalization) | done |
| P214 | Custom Instructions (multiline field) | Features/Settings (Personalization) | done |
| P215 | Prompt Templates: Chat Answer Style, Chat Titles, Meeting Summary Rules; "Edited" badge; editor with Reset to Default and a too-long error | Features/Settings (Personalization) | done |
| P216 | Preview the effective chat system prompt (read-only) | Features/Settings (Personalization) | done |
| P217 | Editable table (Name, Prompt), search, add, edit sheet, delete | Features/Settings (Personalization) | done |
| P218 | Use Memory (switch) | Features/Settings (Personalization) | done |
| P219 | List / Graph view toggle; table (Memory, About, Updated) with search, add, delete | Features/Settings (Personalization) | todo (table done; Graph on hold) |
| P220 | Memory dialog: text, About (You / person / org / project / event…), name, Pin (switch) | Features/Settings (Personalization) | done |
| P221 | Delete All Memories… (confirm) | Features/Settings (Personalization) | done |
| P222 | Knowledge graph view; click an entity for its details, open a meeting or memory | Features/Settings (Personalization) | todo (on hold: designed after the Settings baseline) |
| P223 | Languages You Speak: several, in order, with what the speech model does with them; Script for a model that writes two; the speech model itself (the Default Models setting) | Features/Settings (Personalization) | done |
| P224 | Recognition boost (Off / Light / Normal / Strong), where the speech model takes it | Features/Settings (Personalization) | done |
| P225 | Custom vocabulary table (Term, Sounds like); Term dialog with add, edit, delete and a duplicate error | Features/Settings (Personalization) | done |
| P226 | Model card (size, quant, context, Speed-Up chip) and model picker | Features/Settings (Personalization) | done |
| P227 | Style (Precise / Balanced / Creative, else "Custom"); Avoid Repeating (Off / Light / Strong) | Features/Settings (Personalization) | done |
| P228 | Longest Reply, Thinking Budget pickers | Features/Settings (Personalization) | done |
| P229 | Context Size (with memory estimate), Memory Saver (Off / Half / Quarter), Speed-Up switch, Engine restart | Features/Settings (Personalization) | done |
| P230 | Advanced… sheet sliders: Temperature, Top P, Top K, Min P, Repeat/Presence/Frequency Penalty, DRY Multiplier, Penalties Look Back | Features/Settings (Personalization) | done |
| P231 | Restore Defaults; empty state "no downloaded models" | Features/Settings (Personalization) | done |

## Settings › MCP Servers

| # | Old feature | New location | Status |
|---|---|---|---|
| P232 | `allowAllTools` Run tools without asking (switch) | Features/Settings (MCP) | done |
| P233 | Limits: `toolCallTimeoutSeconds` (10 s to 5 min), `maxToolCalls` (3 to 50), `maxToolOutputChars` (pickers) | Features/Settings (MCP) | done |
| P234 | Add Server, Edit all (raw JSON) | Features/Settings (MCP) | done |
| P235 | Server row: icon, command or masked URL, env/header counts, status, "Always allowed", "Advanced screens on", enable switch | Features/Settings (MCP) | done |
| P236 | Add/Edit dialog: Name, Transport (Command / HTTP / SSE), Command + Arguments + Environment, or URL + Headers | Features/Settings (MCP) | done |
| P237 | Options: connect Timeout (Default, 5–60 s), Always Allow (switch), Advanced Screens (switch, danger confirm) | Features/Settings (MCP) | done |
| P238 | Paste/Edit JSON for one server; Delete Server (confirm); connect error shown in the form | Features/Settings (MCP) | done |
| P239 | JSON editor dialog with "Invalid JSON" error | Features/Settings (MCP) | done |
| P240 | Load-failed callout; empty state | Features/Settings (MCP) | done |

## Settings › Storage

| # | Old feature | New location | Status |
|---|---|---|---|
| P241 | Location path with Copy and Show in Finder | Features/Settings (Storage) | done |
| P242 | Keep periods for Meetings, Recordings, Chats, Images, Dictations (30 / 90 / 120 days / Forever / Delete All…); confirm when shortening | Features/Settings (Storage) | done |
| P243 | Space: Database, Cache (Clear Cache), Models, Total | Features/Settings (Storage) | done |
| P244 | Search Index: Meetings and Chats counts, Synced / Stale, re-index each, Rebuild All (confirm) | Features/Settings (Storage) | done |
| P245 | models.dev catalog Refresh, with a toast | Features/Settings (Storage) | done |

## Settings › Analytics (Usage)

| # | Old feature | New location | Status |
|---|---|---|---|
| P246 | Period tabs Week / Month / All; ‹ › period stepper | Features/Settings (Usage) | done |
| P247 | Lead card: cost or requests, average, stacked bar chart (tap a bar for that day), legend, total, change vs the previous period, unpriced note | Features/Settings (Usage) | done |
| P248 | Most Used with meters; Show Use Cases / Models toggle; Show more / less | Features/Settings (Usage) | done |
| P249 | Requests card (busiest day), Tokens card (in / out / cached %) | Features/Settings (Usage) | done |
| P250 | Model or use-case page: chart, average, Used for / Models, info (provider, requests, tokens, audio, per request, price) | Features/Settings (Usage) | done |
| P251 | Tools page: sortable table (Tool, Calls, Failed, Avg time, Last used) with search | Features/Settings (Usage) | done |
| P252 | Prices page: scopes All / No price / Yours; Input, Output, Per minute; Edit price form; Reset to models.dev | Features/Settings (Usage) | done |
| P253 | Empty, loading and error states | Features/Settings (Usage) | done |

## Settings › Notifications

| # | Old feature | New location | Status |
|---|---|---|---|
| P254 | System permission row (Allowed / Allow / Open Settings) | Features/Settings (Notifications) | done |
| P255 | Switches: meetingReminders, detectedCalls, recordingReady, hexImports, modelDownloads, chatReplies, todoReminders | Features/Settings (Notifications) | done |
| P256 | `meetingLeadMinutes` (1 / 2 / 5 / 10 min before) | Features/Settings (Notifications) | done |

## Settings › Integrations

| # | Old feature | New location | Status |
|---|---|---|---|
| P257 | Integration row: switch, system access row (Allow / Open Settings), denied hint | Features/Settings (Integrations) | done |
| P258 | Calendar (plus a "View week" action) | Features/Settings (Integrations) | done (the "View week" row moves to the Upcoming screen, its entry point) |
| P259 | Reminders with a List picker | Features/Settings (Integrations) | done |
| P260 | Apple Notes (meetings become notes in the "Roci" folder) | Features/Settings (Integrations) | done |
| P261 | Spotlight indexing of meetings | Features/Settings (Integrations) | done |
| P262 | Hex: app running / Open, new-meetings status, Sync now, error | Features/Settings (Integrations) | done |
| P263 | Coding agents: Roci MCP server status, add-to-all-agents switch, Update when outdated, copy manual command | Features/Settings (Integrations) | done |
| P264 | URL actions list with copy: roci://record, stop, ask?q=, meeting/<id>, show, settings | Features/Settings (Integrations) | done |
| P265 | roci:// links handled; "meeting not found" toast | Features/Settings (Integrations) | done (failures show in a native alert) |

## Settings › Shortcuts & About

| # | Old feature | New location | Status |
|---|---|---|---|
| P266 | View-only list of in-app and global shortcuts with keycaps | Features/Settings (Shortcuts, About) | todo |
| P267 | Version number, Check for Updates (result toast) | Features/Settings (Shortcuts, About) | done (v2.0.2: Sparkle shows the result) |
| P268 | GitHub link, copyright, trademark notice | Features/Settings (Shortcuts, About) | todo |
| P269 | Acknowledgements → per-project copyright, licence text, Open website | Features/Settings (Shortcuts, About) | todo |
| P270 | Run Setup Again | Features/Settings (Shortcuts, About) | done (v2.0.2) |
| P271 | Update activity row: available (Release notes / Update now / Later), downloading %, installing, failed (Try again) | Features/Settings (Shortcuts, About) | done (v2.0.2: Sparkle's own update window) |

## Onboarding

| # | Old feature | New location | Status |
|---|---|---|---|
| P272 | Welcome step: features list, Continue, Cancel (when rerun) | Features/Onboarding | done (v2.0.2) |
| P273 | Permissions step: Required (Microphone, System audio) and Optional (Notifications, Calendar); Continue / Not Now | Features/Onboarding | done (v2.0.2) |
| P274 | Setup choice: Apple Intelligence, On this device, Local server, Online provider; Set up later | Features/Onboarding | done (v2.0.2: each choice is set up in Settings › Providers) |
| P275 | Apple Intelligence step (state, Open Settings, defaults list) | Features/Onboarding | superseded (Settings › Providers) |
| P276 | On-device step: Western / Indic set, download size, not-enough-space check | Features/Onboarding | superseded (Settings › Providers) |
| P277 | Local server step: found servers with Use, connect by address, validation | Features/Onboarding | superseded (Settings › Providers) |
| P278 | Providers step, then key step (key, Test via Continue, defaults list) | Features/Onboarding | superseded (Settings › Providers) |
| P279 | Back navigation on each step | Features/Onboarding | done (v2.0.2) |

## Shared UI (user-visible)

| # | Old feature | New location | Status |
|---|---|---|---|
| P280 | Waveform audio player: skip ±, play/pause, elapsed/remaining toggle, volume popover, speed menu, click to seek | UI (components) | todo |
| P281 | Activity tray: collapsible, Clear finished; rows with step/%/detail and actions | UI (components) | todo |
| P282 | Search index rebuild progress rows | UI (components) | todo |
| P283 | Rename dialog (clearable option) | UI (components) | todo |
| P284 | Result views: chart with hover readout and legend; stats; sortable table; source line | UI (components) | todo |
| P285 | PDF pages viewer (lazy render, jump to page) | UI (components) | todo |
| P286 | Native context menus and right-click / long-press MenuArea | UI (components) | todo |
| P287 | Model chips (capabilities), model badge, cost badge | UI (components) | todo |
| P288 | Screen states: loading, error, empty | UI (components) | todo |
| P289 | MCP App "meetings" screen for agents' apps (meeting list or text, host theme) | — | deferred (ADR 0005) |

## Recording

| # | Old feature | New location | Status |
|---|---|---|---|
| P290 | Record button with a red dot. When recording, it reads "Recording · 01:14" with a stop square; clicking it stops | Features/Meetings (Recording) + core | todo |
| P291 | Record button is disabled outside the desktop app and while a start or stop is in progress | Features/Meetings (Recording) + core | todo |
| P292 | One toggle to start or stop recording (shortcuts ⌥⇧R and ⌘K). It does nothing while a start or stop is in progress | Features/Meetings (Recording) + core | todo |
| P293 | Start uses the capture source chosen in Settings › General › Capture (mic, system, or system + mic) | Features/Meetings (Recording) + core | todo |
| P294 | Only one recording at a time ("A recording is already running.") | Features/Meetings (Recording) + core | todo |
| P295 | Default title is "Recording <date time>"; a meeting started from a calendar takes the event title | Features/Meetings (Recording) + core | todo |
| P296 | Starting a recording opens that meeting on its Transcript tab | Features/Meetings (Recording) + core | todo |
| P297 | Pause and resume (round button, Pause ↔ Play glyph; Resume uses the accent tint) | Features/Meetings (Recording) + core | todo |
| P298 | Stop button (red-tinted square); its label changes to "Stopping…" while busy | Features/Meetings (Recording) + core | todo |
| P299 | "Save for Later" (clock icon), shown only while paused: stops and keeps the audio and live transcript, with no transcribe or summary | Features/Meetings (Recording) + core | todo |
| P300 | Recording clock that leaves out paused time; it ticks only while running and the window is visible | Features/Meetings (Recording) + core | todo |
| P301 | Status mark (red recording dot, or paused) next to the clock in the header | Features/Meetings (Recording) + core | todo |
| P302 | Header credit line "Transcribing with <model>" and "Summarizing with <model>" | Features/Meetings (Recording) + core | todo |
| P303 | Record screen title is the meeting title on one truncated line, with an "Ask" (✦) action that opens a chat about the meeting while it records | Features/Meetings (Recording) + core | todo |
| P304 | Typed notes are saved before Stop or Save for Later | Features/Meetings (Recording) + core | todo |
| P305 | Record screen takes over the home column when Live Transcript is on. When it is off, it shows only while that meeting is open | Features/Meetings (Recording) + core | todo |
| P306 | Haptic feedback on start ("pressed") and stop ("landed") | Features/Meetings (Recording) + core | todo |
| P307 | Error toasts: "Failed to start / stop / pause / resume recording" | Features/Meetings (Recording) + core | todo |
| P308 | "Allow Recording" dialog listing Microphone and System Audio Recording, with a Request or Open Settings action on each row | Features/Meetings (Recording) + core | todo |
| P309 | Permission dialog opens automatically when a start is refused for a missing permission | Features/Meetings (Recording) + core | todo |
| P310 | Permission rows recheck when the app regains focus and when a system prompt is answered. "All set. Start the recording again." appears when all are granted | Features/Meetings (Recording) + core | todo |
| P311 | On quit while recording, a confirm dialog "Recording in progress – Stop the recording and save it to History first?" with "Stop and Quit" | Features/Meetings (Recording) + core | done (v2.0.2) |
| P312 | On window close while recording, the same confirm with "Stop Recording", then the window hides. Cancel keeps recording | Features/Meetings (Recording) + core | superseded (closing the window keeps recording; the menu bar item controls it) |
| P313 | Every hour, a "Are you still recording?" notification with Keep recording and Stop now buttons | Features/Meetings (Recording) + core | done (v2.0.2) |
| P314 | If that question is not answered within 5 minutes, recording stops and saves, with a "Recording stopped" notification | Features/Meetings (Recording) + core | done (v2.0.2) |
| P315 | The pending "still recording" notification is withdrawn on Stop | Features/Meetings (Recording) + core | done (v2.0.2) |
| P316 | Menu bar shows recording and paused state | Features/Meetings (Recording) + core | done (v2.0.2) |
| P317 | After a reload, the app reattaches to a recording that is still running. It also follows recorder changes made elsewhere (for example, an iPhone call pausing it) | Features/Meetings (Recording) + core | todo |
| P318 | Activity tray row while recording: label and clock, with Pause/Resume, Save for Later and Stop | Features/Meetings (Recording) + core | todo |
| P319 | Activity tray row "Saved · Not transcribed" after Stop, with Transcribe (only when a speech engine is ready) and Dismiss | Features/Meetings (Recording) + core | todo |
| P320 | Activity tray row "Couldn't record", with the error and Dismiss | Features/Meetings (Recording) + core | todo |
| P321 | Activity tray row per meeting while "Transcribing…" (with part n/total) or "Summarizing…", with Cancel | Features/Meetings (Recording) + core | todo |
| P322 | Activity tray row for a failed transcribe or summarize, with the error and Retry | Features/Meetings (Recording) + core | todo |
| P323 | At launch, recordings cut off by a quit or crash are recovered, and meetings stopped mid-step resume | Features/Meetings (Recording) + core | todo |
| P324 | Pipeline after Stop: transcribe, then summarize. Without a live transcript, it runs only when the auto-transcribe setting is on | Features/Meetings (Recording) + core | todo |
| P325 | One action per meeting: Transcribe, Summarize, Retry or Re-transcribe, or Cancel while running | Features/Meetings (Recording) + core | todo |
| P326 | Cancel keeps what was saved; the meeting then waits for that step again | Features/Meetings (Recording) + core | todo |
| P327 | Notification "<title> – Transcript and summary are ready." when finished | Features/Meetings (Recording) + core | todo |
| P328 | Failure notice "Couldn't transcribe" or "Couldn't summarize". It shows as a toast unless that meeting is open | Features/Meetings (Recording) + core | todo |
| P329 | Error states: "This meeting has no recording to transcribe.", "Couldn't read this meeting's recording file. Try again.", "This meeting no longer exists.", "This meeting has no transcript to summarize." | Features/Meetings (Recording) + core | todo |
| P330 | Calendar attendees are passed to the summary so it can name speakers | Features/Meetings (Recording) + core | todo |
| P331 | If an open meeting is deleted elsewhere, the app leaves it and goes home | Features/Meetings (Recording) + core | todo |
| P332 | Screens refresh automatically on any meeting change (lists, to-dos, knowledge graph) | Features/Meetings (Recording) + core | todo |

## Live Transcript

| # | Old feature | New location | Status |
|---|---|---|---|
| P333 | "Live transcript" pane during recording that keeps the newest line in view unless the user scrolls back | Features/Meetings (Live) + core | todo |
| P334 | Mac and iPad layout: two columns, transcript on the left and notes on the right, each scrolling on its own | Features/Meetings (Live) + core | todo |
| P335 | iPhone layout: segmented control switching between Transcript and Notes | — | deferred (ADR 0021: iOS) |
| P336 | Empty states: "Listening for speech…", "Choose a speech model in Settings › Default Models…", "Live Transcript is off. The transcript is written when you stop." | Features/Meetings (Live) + core | todo |
| P337 | Warning: "Live transcript unavailable. Audio is still recording safely. <reason>" | Features/Meetings (Live) + core | todo |
| P338 | Words a streaming model is still revising show faint under the last line | Features/Meetings (Live) + core | todo |
| P339 | Speaker labels: microphone is "You", system audio is "Others" | Features/Meetings (Live) + core | todo |
| P340 | Streaming mode (one stream per side) when the model supports it; otherwise chunk-by-chunk transcription | Features/Meetings (Live) + core | todo |
| P341 | Removes mic echo of the remote side (uses sound signals, falling back to fuzzy word matching) | Features/Meetings (Live) + core | todo |
| P342 | If more than 2 minutes of audio is waiting, the oldest chunks are dropped so the live text catches up; the final transcript is redone from the recording | Features/Meetings (Live) + core | todo |
| P343 | If no chunks were lost, the live draft becomes the final transcript; if there is a gap, the whole recording is transcribed again | Features/Meetings (Live) + core | todo |
| P344 | A complete draft with no words gives "No speech detected in this recording — transcription skipped." | Features/Meetings (Live) + core | todo |
| P345 | Chunks are joined at their overlap, word by word, and split into sentences | Features/Meetings (Live) + core | todo |
| P346 | The draft survives a window reload mid-recording (session storage) | Features/Meetings (Live) + core | todo |
| P347 | The meeting is added to the search index every ~20 seconds while recording, so chat can find it mid-meeting | Features/Meetings (Live) + core | todo |
| P348 | Chat about a running meeting reads the newest part of its live transcript | Features/Meetings (Live) + core | todo |
| P349 | After Stop, the draft stays on screen until the final transcript is saved | Features/Meetings (Live) + core | todo |
| P350 | Speaker labels in the final transcript come from the live draft or an earlier labelled transcript | Features/Meetings (Live) + core | todo |

## Notes

| # | Old feature | New location | Status |
|---|---|---|---|
| P351 | "Your notes" free-text area during recording, focused automatically, with the placeholder "Type shorthand, one thought per line…" | Features/Meetings (Notes) | todo |
| P352 | Each typed line keeps the recording time and the wall-clock time it was typed | Features/Meetings (Notes) | todo |
| P353 | Autosave 2 seconds after typing stops; also saved when leaving the screen. Lines are added, updated or deleted individually | Features/Meetings (Notes) | todo |
| P354 | After the meeting, a notes pane switch between "AI Summary" (default) and "Your notes" | Features/Meetings (Notes) | todo |
| P355 | AI notes fill in each typed line from the transcript, in time order, followed by the summary's key points | Features/Meetings (Notes) | todo |
| P356 | AI notes have three states per line: waiting (your text), writing (shimmer) and written | Features/Meetings (Notes) | todo |
| P357 | AI notes empty state: "Lines you jot in Your notes are filled in…", or why the summary model can't run | Features/Meetings (Notes) | todo |
| P358 | Opening a meeting's "+ › Note" focuses Your notes | Features/Meetings (Notes) | todo |
| P359 | Per-meeting notes: add, update and delete are shown immediately and rolled back if the save fails | Features/Meetings (Notes) | todo |

## Transcript

| # | Old feature | New location | Status |
|---|---|---|---|
| P360 | Transcript shown as speaker turns, each with the speaker name and start time (for example "0:42") | Features/Meetings (Transcript) | todo |
| P361 | A speaker's lines less than 3 seconds apart are merged into one turn | Features/Meetings (Transcript) | todo |
| P362 | A silence of 30 seconds or more before a turn is marked "<m:ss> pause" | Features/Meetings (Transcript) | todo |
| P363 | Plain-text transcripts are cleaned, split on [Speaker] lines and [m:ss] prefixes, and broken into ~480-character paragraphs | Features/Meetings (Transcript) | todo |
| P364 | Search or citation match is highlighted and scrolled to the middle of the view | Features/Meetings (Transcript) | todo |
| P365 | Empty state: "No transcript available" | Features/Meetings (Transcript) | todo |
| P366 | After Stop, the meeting's Transcript tab keeps the same transcript-beside-notes layout | Features/Meetings (Transcript) | todo |

## Summary

| # | Old feature | New location | Status |
|---|---|---|---|
| P367 | Overview shown as the lead card | Features/Meetings (Summary) | todo |
| P368 | Sections Decisions, Action items, Key points and Next steps, each with an icon and count; empty sections are hidden | Features/Meetings (Summary) | todo |
| P369 | Decisions and Action items sit side by side when both exist | Features/Meetings (Summary) | todo |
| P370 | Action items show owner and due-date chips; the first 5 are shown, then "N more in To-dos" | Features/Meetings (Summary) | todo |
| P371 | Plain markdown summary when there is no structured summary | Features/Meetings (Summary) | todo |
| P372 | Empty state: "No summary yet" | Features/Meetings (Summary) | todo |
| P373 | While the summary is being written: a shimmering overview ("Reading the transcript and writing the summary…") and a status line | Features/Meetings (Summary) | todo |

## Todos

| # | Old feature | New location | Status |
|---|---|---|---|
| P374 | To-dos screen listing every to-do, with the header count "N open · N done" | Features/Todos | todo |
| P375 | Sections Overdue (red heading), Today, Upcoming (soonest first), No date, Completed | Features/Todos | todo |
| P376 | Search across to-do text, meeting title and owner; every word must match | Features/Todos | todo |
| P377 | "Show" filter in the ⋯ menu: All, Open, Today, Overdue, Completed | Features/Todos | todo |
| P378 | Empty states: "No to-dos yet" and "No to-dos match" | Features/Todos | todo |
| P379 | "New To-do" primary action (+) | Features/Todos | todo |
| P380 | New To-do form fields: Title, Date switch with date picker (today or later), Time switch (default 09:00), Meeting picker | Features/Todos | todo |
| P381 | Meeting picker popover with search, newest first, and a "None" option | Features/Todos | todo |
| P382 | New To-do form uses Cancel and Add on Mac, and ✕ and ✓ full screen on iPhone | Features/Todos | todo |
| P383 | Checkbox marks a to-do complete or reopens it (completing clears its reminder) | Features/Todos | todo |
| P384 | Detail line under the title: due date ("Overdue · date" in red), reminder time, meeting title, owner | Features/Todos | todo |
| P385 | ⋯ menu: Edit (open to-dos only) and Delete (destructive, with confirm) | Features/Todos | todo |
| P386 | Inline edit: Enter or blur saves, Escape cancels | Features/Todos | todo |
| P387 | Changes show at once in every list and roll back if the save fails | Features/Todos | todo |
| P388 | Meeting To-dos tab: your to-dos and the AI's action items, in the same sections | Features/Todos | todo |
| P389 | Bell button on a row (lit when a reminder is set), shown only when notifications are available | Features/Todos | todo |
| P390 | Reminder quick options: In 1 hour, In 3 hours, Tomorrow at 9:00 AM, On due date (if the due date is in the future) | Features/Todos | todo |
| P391 | Reminder "Custom date & time…" with date and time pickers, Cancel and Set | Features/Todos | todo |
| P392 | Reminder Set view shows the active reminder and a Remove button | Features/Todos | todo |
| P393 | If notifications are denied, toast "Notifications are off for Roci" with an Open Settings action; on failure, "Couldn't set the reminder" | Features/Todos | todo |
| P394 | Reminder notification buttons: View meeting, Snooze 15 min, Dismiss (a to-do with no meeting has no View meeting) | Features/Todos | todo |

## Reminders

| # | Old feature | New location | Status |
|---|---|---|---|
| P395 | Two-way sync between to-dos and Apple Reminders in a chosen list; each reminder is tagged with its to-do id | macos/Platform/Calendar (Reminders) | todo |
| P396 | New to-dos become reminders; edits and completion update the reminder; deleted to-dos remove it | macos/Platform/Calendar (Reminders) | todo |
| P397 | Reminder notes read "From “<meeting>” in Roci", and the due date is carried over | macos/Platform/Calendar (Reminders) | todo |
| P398 | When the integration is turned on, all open to-dos are sent once | macos/Platform/Calendar (Reminders) | todo |
| P399 | Completion changed in Reminders is pulled back into to-dos when the Reminders database changes | macos/Platform/Calendar (Reminders) | todo |
| P400 | Asks for Reminders access; can pick from a list of lists or create the list by title | macos/Platform/Calendar (Reminders) | todo |

## Calendar

| # | Old feature | New location | Status |
|---|---|---|---|
| P401 | "Upcoming" screen: time grid with a week on Mac and a day on iPhone | Features/Calendar + Platform/Calendar | todo |
| P402 | Back and forward buttons; clicking the month title opens a date picker | Features/Calendar + Platform/Calendar | todo |
| P403 | "Today" link appears only after moving away from today | Features/Calendar + Platform/Calendar | todo |
| P404 | Grid follows today across midnight or wake unless the user picked a day | Features/Calendar + Platform/Calendar | todo |
| P405 | Grid layout: week number (W##) using the system's first weekday, day headers, today's date in a red circle | Features/Calendar + Platform/Calendar | todo |
| P406 | "all-day" strip with event pills, shown only when there are all-day events | Features/Calendar + Platform/Calendar | todo |
| P407 | Hour labels and lines; a red current-time pill and line (dim across the week, solid across today) | Features/Calendar + Platform/Calendar | todo |
| P408 | Opens scrolled to the current hour minus 1 | Features/Calendar + Platform/Calendar | todo |
| P409 | Event blocks in their calendar colour, with title and start–end time; overlapping events sit side by side | Features/Calendar + Platform/Calendar | todo |
| P410 | Link icon on an event that has a recorded meeting | Features/Calendar + Platform/Calendar | todo |
| P411 | Cancelled events are hidden | Features/Calendar + Platform/Calendar | todo |
| P412 | Previous week stays on screen while the next one loads (no blank flash) | Features/Calendar + Platform/Calendar | todo |
| P413 | Grid updates live on calendar changes | Features/Calendar + Platform/Calendar | todo |
| P414 | Event popover: title, when (all-day, same day, or a span), location | Features/Calendar + Platform/Calendar | todo |
| P415 | Popover call row: provider name or "No call link", with a Join button that opens the call URL | Features/Calendar + Platform/Calendar | todo |
| P416 | Popover "Record" or "Join & Record" action, offered from the reminder lead time before start until the event ends, only if not recording and not already recorded | Features/Calendar + Platform/Calendar | todo |
| P417 | Popover "Open meeting" (↗) when the event was already recorded | Features/Calendar + Platform/Calendar | todo |
| P418 | Popover invitees (declined ones excluded): first 5, then "+N" | Features/Calendar + Platform/Calendar | todo |
| P419 | Popover shows the calendar name and cleaned notes (URLs, HTML and Meet/Teams boilerplate removed) | Features/Calendar + Platform/Calendar | todo |
| P420 | Toast "Couldn't start recording" when recording from an event fails | Features/Calendar + Platform/Calendar | todo |
| P421 | Empty state when the integration is off: "Calendar integration is not enabled", with Open Settings | Features/Calendar + Platform/Calendar | todo |
| P422 | Empty state when access is denied: "Calendar access is off", with Open Settings | Features/Calendar + Platform/Calendar | todo |
| P423 | Empty state when reading fails: "Couldn't read your calendar", with Try Again | Features/Calendar + Platform/Calendar | todo |
| P424 | A recorded meeting is matched to a single occurrence of a recurring event (newest if recorded twice) | Features/Calendar + Platform/Calendar | todo |
| P425 | Meeting reminders: setting to turn them on or off, and a lead time of 1, 2 (default), 5 or 10 minutes | Features/Calendar + Platform/Calendar | todo |
| P426 | Record or "Join & record" from a reminder notification (Join opens the call link first) | Features/Calendar + Platform/Calendar | todo |
| P427 | Recording from an event attaches its title, attendees (declined excluded), start and end, and meeting URL | Features/Calendar + Platform/Calendar | todo |
| P428 | Calendar reading also feeds the menu bar's Upcoming Meetings (the next three, each a card opening Join & Record and Record) and call detection | Features/Calendar + Platform/Calendar | todo |
| P429 | Asks for calendar access and checks its status | Features/Calendar + Platform/Calendar | todo |

## Dictations

| # | Old feature | New location | Status |
|---|---|---|---|
| P430 | Dictations list, newest first, grouped under Today, Yesterday, then dates; each row shows the text and time of day | Features/Dictations | done |
| P431 | Search dictation text ("Search dictations"; "No dictations match") | Features/Dictations | done |
| P432 | Mac: list beside the selected dictation, with the newest selected by default. iPhone: tap opens the detail | Features/Dictations | done (changed 2026-12-08: opens in place, no list beside a detail; docs/design-system.md §7) |
| P433 | Detail: time as the title, day · length, model badge and cost badge, then the full text (selectable) | Features/Dictations | partial (no cost badge: the cost isn't on the dictation row) |
| P434 | Copy button copies as rich text and shows a "Copied" toast | Features/Dictations | partial (plain text; the button's check stands for the toast) |
| P435 | Delete with confirm; on failure, rolls back with "Couldn’t delete the dictation" | Features/Dictations | done |
| P436 | Empty state: "Dictations you make appear here." (loads up to 500) | Features/Dictations | done |

## Import

| # | Old feature | New location | Status |
|---|---|---|---|
| P437 | "Import Meeting" in the + menu (Mac) or + sheet (phone): From Audio Recording, From Transcript | Features/Meetings (Import) + Platform/Audio | todo |
| P438 | Audio import: file dialog ("Select audio files"), multiple files, wav, mp3, m4a, webm, ogg, flac | Features/Meetings (Import) + Platform/Audio | partial (v2.0.2: wav, mp3, m4a, aac, flac, caf, aiff; not webm or ogg) |
| P439 | Transcript import: file dialog ("Select transcript files"), multiple files, srt, vtt | Features/Meetings (Import) + Platform/Audio | todo |
| P440 | Meeting title is the file name without its extension | Features/Meetings (Import) + Platform/Audio | todo |
| P441 | Audio file is copied into recordings, then transcribed and summarized by the pipeline | Features/Meetings (Import) + Platform/Audio | todo |
| P442 | Subtitle files are converted to plain text (timecodes, cue ids, tags, STYLE and NOTE blocks removed), then summarized | Features/Meetings (Import) + Platform/Audio | todo |
| P443 | Error for files over the 500 MB limit: "File too large (X MB). Max: 500MB" | Features/Meetings (Import) + Platform/Audio | todo |
| P444 | One Activity row per file: Queued, Reading file..., Starting..., Done, Cancelled or an error, with Cancel | Features/Meetings (Import) + Platform/Audio | todo |
| P445 | Done and Cancelled rows remove themselves after a delay | Features/Meetings (Import) + Platform/Audio | todo |
| P446 | Imports run one at a time or in parallel (setting: default 2, max 5) | Features/Meetings (Import) + Platform/Audio | todo |
| P447 | Cancel one import job, or cancel all | Features/Meetings (Import) + Platform/Audio | todo |

## Hex

| # | Old feature | New location | Status |
|---|---|---|---|
| P448 | Read-only import of finished Hex meetings as `hex-<id>` meetings; Roci never writes to Hex | core + Features/Settings (Integrations) | todo |
| P449 | Catch-up imports every finished Hex meeting not yet in Roci; one at a time, and failures are retried on the next sync | core + Features/Settings (Integrations) | todo |
| P450 | Hex's own notes (title and summary) are kept as the summary; meetings without notes are summarized by the pipeline | core + Features/Settings (Integrations) | todo |
| P451 | Watches for finished Hex meetings and imports each new one automatically | core + Features/Settings (Integrations) | todo |
| P452 | Watcher state: live, Labs off, or waiting | core + Features/Settings (Integrations) | todo |
| P453 | Hex transcript speakers become "You" (microphone) and "Others" (system) | core + Features/Settings (Integrations) | todo |
| P454 | Notification kind "Hex meetings imported" | core + Features/Settings (Integrations) | todo |

## Apple Notes

| # | Old feature | New location | Status |
|---|---|---|---|
| P455 | One-way sync of each saved meeting to an Apple Notes note in the "Roci" folder | macos/Platform/Notes | todo |
| P456 | Re-saving a meeting updates the same note, found by a "Roci meeting <id>" tag line | macos/Platform/Notes | todo |
| P457 | Note content: title, date, Summary, Key points, Decisions, Action items, Next steps, transcript with bold speaker names | macos/Platform/Notes | todo |
| P458 | Only meetings created after the integration was turned on are sent | macos/Platform/Notes | todo |
| P459 | Asks for Automation consent for Notes; denied hint points to System Settings › Privacy & Security › Automation | macos/Platform/Notes | todo |

## Notifications

| # | Old feature | New location | Status |
|---|---|---|---|
| P460 | Settings switch per kind: Meeting reminders, Detected calls, Recording ready, Hex meetings imported, Model downloads, Chat replies, To-do reminders | macos/Platform/Notifications | todo |
| P461 | Permission is asked the first time the user turns on something that notifies, not at launch | macos/Platform/Notifications | todo |
| P462 | Notifications scheduled for a set time are delivered by the system even when the app is idle; reposting with the same id replaces the earlier one | macos/Platform/Notifications | todo |
| P463 | Notification action buttons (categories) for to-do reminders and recording timeout | macos/Platform/Notifications | todo |
| P464 | Handles clicks on a notification and its buttons (open, a button, dismiss) | macos/Platform/Notifications | todo |

## History

| # | Old feature | New location | Status |
|---|---|---|---|
| P465 | Sidebar list of meetings and chats together, sorted by time, loading more pages as you scroll | Features/Shell (Sidebar) | todo |
| P466 | Placeholder rows while loading and while loading more | Features/Shell (Sidebar) | todo |
| P467 | Empty states: "No recordings or chats yet" and "No items match your search" | Features/Shell (Sidebar) | todo |
| P468 | Meeting row shows a status icon for its phase, or a pulsing speaker icon while its audio plays | Features/Shell (Sidebar) | todo |
| P469 | Row ⋯ menu: phase action (Transcribe, Summarize, Retry, Re-transcribe or Cancel; only with a recording and when the AI is ready), Rename, Delete | Features/Shell (Sidebar) | todo |
| P470 | Rename dialog for meetings and chats | Features/Shell (Sidebar) | todo |
| P471 | Delete confirm explains what goes with it ("Its transcript, summary, notes, to-dos, reminders and recording are deleted… Chats about it are kept.") | Features/Shell (Sidebar) | todo |
| P472 | Deleting the open meeting leaves it first; on failure, toast "Couldn't delete meeting/chat" | Features/Shell (Sidebar) | todo |
| P473 | Search typed text is highlighted in row titles | Features/Shell (Sidebar) | todo |
| P474 | ⌘K and iPhone sidebar search: titles match instantly from the first letter | Features/Search | todo |
| P475 | Matches inside transcripts and messages (with highlighted excerpts) are added below title matches, from 2 characters, after a 150 ms pause | Features/Shell (Sidebar) | todo |
| P476 | Search returns 6 matches per kind and flags when more exist ("Show all") | Features/Shell (Sidebar) | todo |
| P477 | Search error "Search index unavailable"; title matches still show | Features/Shell (Sidebar) | todo |
| P478 | Opening a meeting from the sidebar, search or a `roci://meeting/<id>` link | Features/Shell (Sidebar) | todo |
| P479 | Meeting status labels: Recording, Paused, Not transcribed, Transcribing n/total, Not summarized, Summarizing, Couldn't record/transcribe/summarize, Ready | Features/Shell (Sidebar) | todo |

## Knowledge

| # | Old feature | New location | Status |
|---|---|---|---|
| P480 | One list with three sections in this order: Documents, Meetings, Chats | Features/Knowledge | todo |
| P481 | Scope bar (All · Documents · Meetings · Chats) narrows the list | Features/Knowledge | todo |
| P482 | ⋯ "More" menu, File type filter: All files / PDF / Markdown / Text and CSV (meetings and chats show only for All files) | Features/Knowledge | todo |
| P483 | ⋯ "More" menu, State filter: Any / Indexing / Couldn't read | Features/Knowledge | todo |
| P484 | ⋯ "More" menu, Sort: Newest / Name | Features/Knowledge | todo |
| P485 | "Search knowledge" field filters documents, meetings and chats by name (no case match) | Features/Knowledge | todo |
| P486 | "Nothing matches" line when the filters or search hide everything | Features/Knowledge | todo |
| P487 | Empty state "Ask about your documents", with Add files button; Mac text adds "or drop them here" | Features/Knowledge | todo |
| P488 | Loading state, and error state "Couldn't load your documents" | Features/Knowledge | todo |
| P489 | "Add files" primary action opens a file picker limited to PDF, text and Markdown | Features/Knowledge | todo |
| P490 | Drag files from Finder and drop them anywhere on the Knowledge screen to add them | Features/Knowledge | todo |
| P491 | Unsupported file gives the toast "<name> isn't a PDF, text or Markdown file"; other files still get added | Features/Knowledge | todo |
| P492 | New file shows in the list at once (optimistic) and cannot be selected until it is saved | Features/Knowledge | todo |
| P493 | Each file is added on its own; a failure gives the toast "Couldn't add <name>" | Features/Knowledge | todo |
| P494 | Row shows the file type icon, name, and facts line "PDF · 1.2 MB · Today" | Features/Knowledge | todo |
| P495 | Indexing state mark on each row: Indexing… / Ready / Couldn't read (live from the knowledge://source event) | Features/Knowledge | todo |
| P496 | Meeting and chat rows show an indexing state only after they have been read | Features/Knowledge | todo |
| P497 | Up to 50 meetings and 50 chats listed, newest first | Features/Knowledge | todo |
| P498 | List and detail side by side on Mac; the first item is auto-selected when nothing is selected | Features/Knowledge | todo |
| P499 | Selection and filter are kept when you leave and come back | Features/Knowledge | todo |
| P500 | Document detail pane: name, facts, indexing badge, and the indexing error text if any | Features/Knowledge | todo |
| P501 | Document detail actions: ✦ Ask, ⤢ "Open in its own window", ⋯ Delete document (in the header and the bottom bar) | Features/Knowledge | todo |
| P502 | Delete document asks "Delete this document?" first; optimistic, with toast "Couldn't delete the document" on failure | Features/Knowledge | todo |
| P503 | After a delete, chats that showed the document show it as removed | Features/Knowledge | todo |
| P504 | Document body: PDF pages drawn by pdf.js; Markdown drawn as Markdown; plain text kept as typed; text can be selected | Features/Knowledge | todo |
| P505 | Unreadable or missing file shows "Couldn't read <name>"; a PDF render error also shows a toast | Features/Knowledge | todo |
| P506 | Meeting preview in the pane: its summary in Markdown, or "No summary yet." | Features/Knowledge | todo |
| P507 | Chat preview in the pane: the conversation, with You and Roci labels | Features/Knowledge | todo |
| P508 | Preview actions: "Open in Meetings" / "Open in Chats"; ✦ Ask about a meeting opens it with a new chat | Features/Knowledge | todo |
| P509 | Leaving Knowledge for a meeting or chat leaves a back control that returns to Knowledge | Features/Knowledge | todo |
| P510 | Sidebar destination "Knowledge" | Features/Knowledge | todo |

## Document reader

| # | Old feature | New location | Status |
|---|---|---|---|
| P511 | Mac: each document opens in its own window (1180×820, at least 720×520); several can be open; ⌘W closes | Features/Knowledge (Reader window) | todo |
| P512 | One window per document; opening it again brings that window forward and shows the requested page | Features/Knowledge (Reader window) | todo |
| P513 | Opens at the page an answer cited (page pill from chat) | Features/Knowledge (Reader window) | todo |
| P514 | Header: file icon, name, facts and indexing badge, in a titlebar with overlay traffic lights | Features/Knowledge (Reader window) | todo |
| P515 | ✦ Ask opens a chat column (w-80) beside the pages; it starts a new chat with the document attached as Search | Features/Knowledge (Reader window) | todo |
| P516 | Chat placeholder "Ask about this document" | Features/Knowledge (Reader window) | todo |
| P517 | Document not found: empty state "Couldn't read <path>" | Features/Knowledge (Reader window) | todo |
| P518 | PDF pages render lazily (800px ahead), at most 860px wide, each labelled "Page N" | Features/Knowledge (Reader window) | todo |
| P519 | Native PDF text extraction page by page with PDFKit; errors for a locked PDF or one that cannot be opened | Features/Knowledge (Reader window) | todo |

## Knowledge graph

| # | Old feature | New location | Status |
|---|---|---|---|
| P520 | Graph of people, organizations, projects, events, topics, meetings and memories; nodes coloured by kind and sized by how central they are | Features/Knowledge (Graph) | todo |
| P521 | Clicking a node highlights it and its neighbours and shows link names; hovering does the same | Features/Knowledge (Graph) | todo |
| P522 | Zoom with ⌘-scroll or a two-finger pinch inline; drag and scroll freely when expanded | Features/Knowledge (Graph) | todo |
| P523 | ⤢ Expand opens the graph full screen in a sheet; Esc or × closes it | Features/Knowledge (Graph) | todo |
| P524 | Legend: People, Organizations, Projects, Events, Topics, Meetings, Memories | Features/Knowledge (Graph) | todo |
| P525 | Selecting an entity shows "What You Approved" facts, Relations (each with its meeting) and its Meetings | Features/Knowledge (Graph) | todo |
| P526 | Clicking a meeting node opens the meeting; clicking a memory node opens the memory editor | Features/Knowledge (Graph) | todo |
| P527 | "Most Discussed" list of top entities, as an accessible text version of the graph | Features/Knowledge (Graph) | todo |
| P528 | Empty state "Nothing linked yet", with different text for the whole graph and for one meeting | Features/Knowledge (Graph) | todo |
| P529 | Meeting "Related" tab: the graph around the meeting, plus "Also Discussed In" meetings with the names they share | Features/Knowledge (Graph) | todo |

## Memory

| # | Old feature | New location | Status |
|---|---|---|---|
| P530 | Settings › Personalization › Memory page | Features/Memories | todo |
| P531 | "Use Memory" switch, with a footer explaining that nothing is saved without approval | Features/Memories | todo |
| P532 | List / Graph switch for how saved memories are shown | Features/Memories | todo |
| P533 | Saved Memories table with columns Memory / About / Updated (relative time); a list on iPhone | Features/Memories | todo |
| P534 | "Search Memories" field over the text and the subject | Features/Memories | todo |
| P535 | + Add Memory; empty text "No memories yet. Click + to add one." | Features/Memories | todo |
| P536 | Delete one memory from the list | Features/Memories | todo |
| P537 | "Delete All Memories…" asks first ("Roci forgets everything it knows about you…") | Features/Memories | todo |
| P538 | Add/Edit Memory sheet: text (500 characters max), with the placeholder example | Features/Memories | todo |
| P539 | Memory "About" picker: You / Person / Organization / Project / Event / Topic, plus a name field (100 characters max) | Features/Memories | todo |
| P540 | "Pin" switch: pinned memories are always in the chat prompt | Features/Memories | todo |
| P541 | Edits show at once (optimistic) and roll back if the save fails | Features/Memories | todo |
| P542 | Chat: card above the composer for memories the AI proposes, "Remember this?" / "Remember N things?" | Features/Memories | todo |
| P543 | Proposal card actions: Save, Not Now, edit text first, remove one item (when there are several) | Features/Memories | todo |
| P544 | Proposals can be update ("old → new") or forget, with the subject shown under the text | Features/Memories | todo |
| P545 | Card shows "Saved to memory" once committed; per-item error state | Features/Memories | todo |
| P546 | A dismissed proposal is not proposed again in the same session | Features/Memories | todo |
| P547 | Up to 2000 characters of memories go in the chat system prompt (pinned first, then newest); the rest are found through the find tool | Features/Memories | todo |
| P548 | Tool call titles: "Searching/Searched memories", "Drafting memory", "Drafting memory removal" | Features/Memories | todo |
| P549 | Coding agents connected over MCP can read memories but not write them | Features/Memories | todo |

## Gallery

| # | Old feature | New location | Status |
|---|---|---|---|
| P550 | Gallery screen with a folder switch: Images / Audio / Video | Features/Library | todo |
| P551 | Header shows the count for the folder ("12 images") | Features/Library | todo |
| P552 | Items grouped by day (Today, Yesterday, then dates), newest first | Features/Library | todo |
| P553 | Infinite scroll: 60 items per page, more load near the end | Features/Library | todo |
| P554 | Images: thumbnail grid (3 to 6 columns by width), rounded tiles | Features/Library | todo |
| P555 | Thumbnails are 512px JPEGs saved beside each image | Features/Library | todo |
| P556 | Tile opens the image full size in a viewer, with the prompt, model badge, aspect ratio and date | Features/Library | todo |
| P557 | "Open chat" button in the image viewer goes to the chat that made the image | Features/Library | todo |
| P558 | Audio: cards for replies saved from Read Aloud, with the text, an audio player, time and length | Features/Library | todo |
| P559 | Video: cards with a video player | Features/Library | todo |
| P560 | Delete a recording or video (trash button) after a confirm; optimistic, with toast "Couldn't delete it" | Features/Library | todo |
| P561 | Empty text for each folder ("Images you create in chat appear here.", etc.) | Features/Library | todo |
| P562 | Load error "Couldn't load this folder" | Features/Library | todo |

## Image generation

| # | Old feature | New location | Status |
|---|---|---|---|
| P563 | Chat tool generate_image: the chat model writes the prompt and the chosen image model draws it | Features/Chat + Features/Settings | todo |
| P564 | Tools menu row "Image generation" with a switch, "via <model>"; until a model is chosen, the row opens Settings ("Choose an image model in Settings") | Features/Chat + Features/Settings | todo |
| P565 | Settings › Default Models › Images: image model picker with "Off" (OpenAI, Gemini) | Features/Chat + Features/Settings | todo |
| P566 | Aspect ratios 1:1, 16:9, 9:16, 4:3, 3:4 (mapped to pixel sizes for OpenAI); 120 s timeout | Features/Chat + Features/Settings | todo |
| P567 | Generated image shown inline in the reply; click opens the viewer; a removed file shows "removed" | Features/Chat + Features/Settings | todo |
| P568 | Each image is saved as an asset with its prompt, provider, model and aspect ratio; usage is recorded against the chat | Features/Chat + Features/Settings | todo |

## Read aloud and voices

| # | Old feature | New location | Status |
|---|---|---|---|
| P569 | Read aloud button on replies (speaker → spinner → stop) | Features/Chat + Features/Settings | todo |
| P570 | Spoken part of the reply is highlighted as it plays | Features/Chat + Features/Settings | todo |
| P571 | "Save audio" button saves the spoken reply to Gallery › Audio (as WAV) | Features/Chat + Features/Settings | todo |
| P572 | Settings Speech engine picker: system voices (built in), downloadable voice models, cloud voices (OpenAI, Gemini) | Features/Chat + Features/Settings | todo |
| P573 | Voice picker, with notes such as Premium or Enhanced; the list refreshes when the app regains focus | Features/Chat + Features/Settings | todo |
| P574 | Play/Stop sample button for the chosen voice ("Hi! This is how your replies will sound…") | Features/Chat + Features/Settings | todo |
| P575 | Cloud voices: OpenAI's alloy…shimmer, Gemini's Kore…Zephyr; long replies read in chunks of 2000 characters | Features/Chat + Features/Settings | done |

## Models (on-device)

| # | Old feature | New location | Status |
|---|---|---|---|
| P576 | Providers › "On this device" page: Built in section (Apple Intelligence, system voices) | Features/Models | todo |
| P577 | Downloadable models grouped by job: Chat, Transcription, Speech, Search | Features/Models | todo |
| P578 | Model row: maker icon, name, capability chips (once downloaded), size column | Features/Models | todo |
| P579 | Download button, then "■ 26%" while downloading (click cancels; partial files kept so it resumes), then Delete | Features/Models | todo |
| P580 | "Preparing…" shown before progress is known | Features/Models | todo |
| P581 | iPhone: compact icon control (download, progress ring with stop, delete) | — | deferred (ADR 0021: iOS) |
| P582 | Delete model asks "Delete <name>? Frees <size>. You can download it again anytime." | Features/Models | todo |
| P583 | Activity tray row "Downloading <name>" with %, "X of Y" and Cancel; "Checking <name>" while verifying | Features/Models | todo |
| P584 | Notice "<name> is ready" when done, or "<name> didn't download" with the error | Features/Models | todo |
| P585 | An interrupted download of a selected model resumes on the next launch | Features/Models | todo |

## Model picker and Default Models

| # | Old feature | New location | Status |
|---|---|---|---|
| P586 | Chat model picker: a native menu on Mac with provider headers, icons, a grey facts line and a checkmark | Features/Chat (Model picker) | done |
| P587 | Facts line: Vision · Audio · Video · PDF · Tools · Thinking · Loaded | Features/Chat (Model picker) | todo |
| P588 | "Needs setup" section; rows show "Download", "Downloading N%" or "Allow access" | Features/Chat (Model picker) | done |
| P589 | iPhone/iPad: searchable popover "Search models…", "No models found", green dot for a loaded model | — | deferred (ADR 0021: iOS) |
| P590 | Once a chat has answered, other providers' models are greyed and the menu says why | Features/Chat (Model picker) | done |
| P591 | Icon-only or compact form for a narrow composer | Features/Chat (Model picker) | dropped (the composer is the same at every width) |
| P592 | Model maker avatars, shown when the "showModelAvatars" setting is on | Features/Chat (Model picker) | done |

## Services (user-visible)

| # | Old feature | New location | Status |
|---|---|---|---|
| P593 | Plain-sentence errors: bad API key, rate limit, too long for model, rejected, offline, "Stopped.", bad reply, unsupported feature | Client + core | todo |
| P594 | A prompt that does not fit is retried once, shorter | Client + core | todo |
| P595 | Meeting analysis: title, summary, action items and categories; long transcripts trimmed with "[…]" | Client + core | todo |
| P596 | Model lists read from each provider (Ollama, LM Studio, llama-server, Gemini, OpenAI-style) with context and capabilities | Client + core | todo |
| P597 | Keep periods apply on their own: a purge now, then a timer to the next item due; screens refresh | Client + core | todo |
| P598 | Space used: database, cache (Clear Cache), models, total; models.dev catalog Refresh | Client + core | todo |
| P599 | Audio/API cache with a time limit and a size cap | Client + core | todo |
| P600 | Deleting an asset row deletes its file; removed media shows a "removed" placeholder in chats | Client + core | todo |

## Menu bar

| # | Old feature | New location | Status |
|---|---|---|---|
| P601 | Status item with a template icon; a red dot is added while recording; VoiceOver title "Roci, recording" | macos/Platform/MenuBar | partial (v2.0.2: SF Symbol, record mark while recording; the app mark isn't a template image yet) |
| P602 | Tooltip and show/hide of the status item | macos/Platform/MenuBar | done (v2.0.2: Settings › General shows or hides it) |
| P603 | Rows with green/yellow/red status dots, icons, checkmarks, ⌘ shortcuts and submenus | macos/Platform/MenuBar | todo |
| P604 | Menu updates live while open (recording timer, downloads); refreshes as it opens (upcoming meetings' times) | macos/Platform/MenuBar | todo |

## Native integrations

| # | Old feature | New location | Status |
|---|---|---|---|
| P605 | "Ask Roci" intent asks for a question and opens a new chat ("Ask Roci" phrase) | macos/Platform | todo |
| P606 | "Start Recording" / "Stop Recording" intents, with Siri phrases | macos/Platform | todo |
| P607 | "Roci Settings" intent opens Settings | macos/Platform | todo |
| P608 | Intents that launch Roci are queued until the app is ready | macos/Platform | todo |
| P609 | roci://record, roci://stop, roci://ask?q=, roci://meeting/<id>, roci://settings | macos/Platform | todo |
| P610 | Settings list of the URL actions with "Copy link" ("Link copied"); "That meeting isn't in Roci." when the meeting is not found | macos/Platform | todo |
| P611 | Meetings indexed in Core Spotlight (title, description, keywords, date) when the integration is on | macos/Platform | todo |
| P612 | Opening a Spotlight result opens the meeting in Roci; turning it off clears all items | macos/Platform | todo |
| P613 | Saves each meeting's summary and transcript as a note in a folder (folder created if missing); updates the same note via its tag | macos/Platform | todo |
| P614 | Automation permission check and prompt (launches Notes hidden); "isn't allowed to control Notes" error | macos/Platform | todo |
| P615 | Permission status and request; banners shown even when Roci is in front, with sound | macos/Platform | todo |
| P616 | Scheduled notifications at an exact time, kept through sleep and clock changes; replace by id; withdraw by id or prefix | macos/Platform | todo |
| P617 | To-do reminder actions: View meeting, Snooze 15 min, Dismiss | macos/Platform | todo |
| P618 | Recording time-out actions: Keep recording, Stop now | macos/Platform | done (v2.0.2) |
| P619 | Clicking a notification opens the app (open/dismiss sent back to the app) | macos/Platform | todo |
| P620 | Calendar access request and status; events by date range with title, times, all-day, cancelled, free, calendar name and colour, location, notes, URL, organizer, attendees | macos/Platform | todo |
| P621 | Upcoming events refresh on calendar change, new day, time zone change and wake; remote accounts are refreshed | macos/Platform | todo |
| P622 | Meeting to-dos synced to a Reminders list (created if missing): title, notes, all-day due date, completed state, roci link | macos/Platform | todo |
| P623 | Completing a to-do in Reminders marks it done in Roci; to-dos removed in Roci are deleted there; one deleted in Reminders is not re-created on edit | macos/Platform | todo |
| P624 | Floating guide beside System Settings › Privacy & Security: "Drag Roci into the X list above" with a draggable app tile | macos/Platform | todo |
| P625 | Microphone variant: "Switch on Roci in the Microphone list above" (no drag) | macos/Platform | todo |
| P626 | App tile flies from the click to the guide (skipped when Reduce Motion is on) | macos/Platform | todo |
| P627 | Guide follows the Settings window and closes itself once the permission is granted or Settings closes | macos/Platform | todo |
| P628 | Covers Accessibility (renamed list on macOS 27), Microphone, System Audio Recording Only, Screen & System Audio Recording | macos/Platform | todo |
| P629 | Permission row control: Allowed, Allow, or Open Settings | macos/Platform | todo |
| P630 | Usage text for Microphone, system audio, Screen Recording, Calendars, Reminders, Speech Recognition, Apple Events, Local Network | macos/Platform | todo |
| P631 | System alert for every confirm: app icon, title, one line, Cancel (Esc); a destructive button is red and does not take Return | macos/Platform | todo |
| P632 | Native popup menu: section headers, two-line rows with icon and subtitle, switch rows that keep the menu open, a leading switch that toggles all, submenus | macos/Platform | todo |
| P633 | Availability check (not eligible / turned off / model not ready); guided JSON generation; streamed chat; cancel; time-out | macos/Platform | todo |
| P634 | Status, permission request, language model download, file transcription, live streams (several at once); errors for language not supported, permission off, model not downloaded | macos/Platform | todo |
