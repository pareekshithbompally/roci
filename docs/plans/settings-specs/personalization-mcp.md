# Spec: Personalization and MCP Servers (from the old app)

Legacy root `legacy/web/src/`; `PC` = `config/personalization.config.ts`, `MC` = `config/mcp.config.ts`,
`P/` = `features/personalization/`, `M/` = `features/settings/components/mcp/`.

## Personalization (AI group; art `personalization`)

Landing: one untitled section, footer "Kept on this device; a model sees it only as part of a request." Drill rows:
"Prompts", "Saved Prompts", "Memory", "Vocabulary" (muted "n term(s)" when n > 0), "Model Tuning".

Everything except Memory's list lives in setting `personalization` (read-merge-write, saved on each change):
`{profile{name, about}, responses{length, tone, format}, customInstructions, templates{chatStyle, chatTitles,
summaryRules}, savedPrompts[{id,name,prompt}], memory{enabled}, vocabulary[{term, soundsLike[]}], recognitionBoost,
spokenLanguage, modelTuning{modelId: {key: value}}}`.

### Prompts
- Section "About You", footer "Roci uses this in chat and summaries, so it can tell who “You” is and what matters to
  you.": "Name" (field, placeholder "What Roci calls you", max 60) → profile.name; "Your Work" (3 lines, placeholder
  "Your role, your team, what you work on", max 1000) → profile.about.
- Section "Responses", footer "How chat answers read, with any model." (when templates.chatStyle set: "Your edited
  Chat Answer Style is in use." and rows disabled): "Length" segmented Brief/Balanced/Detailed (brief|balanced|
  detailed, default balanced); "Tone" Default/Direct/Friendly/Formal (default); "Formatting" Prose/Automatic/
  Structured (prose|auto|structured, default auto).
- Untitled section, footer "Roci follows these in every chat, unless they conflict with its own rules.": "Custom
  Instructions" 5 lines, placeholder "For example: Use metric units. Explain technical terms briefly.", max 1500.
- Section "Prompt Templates", footer "Rewrite the instructions Roci gives a model for each task. Reset to Default
  restores Roci’s text.": drill rows "Chat Answer Style" (chatStyle), "Chat Titles" (chatTitles), "Meeting Summary
  Rules" (summaryRules), badge "Edited" when set.
  - Sheet "Edit {label}": code text area (saved text or Roci's default for the current responses); "Save" (disabled
    blank or > 3000: "A template holds at most 3000 characters."); aside "Reset to Default" (disabled when equal).
    Saving text equal to the default removes the key. Dirty close: "Discard Changes?" Discard / Keep Editing.
- Untitled section: drill "View System Prompt…" → sheet "System Prompt", helper "Sent to the chat model with every
  message: Roci’s instructions, with yours added. Shown with your selected tools.", read-only code, "Done".
- MISSING exports: template default (`roci_ai::prompts::templates::get_prompt_template_default(id, responses)`),
  system prompt preview (`make_chat_system_prompt`, private in `crates/api/src/chat.rs`).

### Saved Prompts
- List section "Saved Prompts", footer "Type / in the chat box to use one. It fills the chat box, ready to edit or
  send." Table Name | Prompt (muted, truncated), + / −, search "Search Prompts" (when rows), add "Add Prompt", remove
  "Delete Prompt" (no confirm), empty "No saved prompts yet. Click + to add one."
- Sheet "Add Prompt"/"Edit Prompt": "Name" (placeholder "Weekly status update", max 60), "Prompt" (6 lines,
  placeholder "Write my weekly status update from this week’s meetings and to-dos.", max 4000); Save needs both;
  trimmed; new id = UUID. Limit 200.

### Memory
- Untitled section, footer "Roci uses what it knows about you in every chat, and may suggest something to remember.
  Nothing is saved until you approve it.": switch "Use Memory" (default on; off only when false) → memory.enabled.
- Segmented "List" | "Graph" (view state). Graph = knowledge graph (`getKnowledgeGraph(focus: nil, limit:)`).
- List "Saved Memories", footer "Kept on this device. Chat models read them in the system prompt, and coding agents
  you connect to Roci can look them up." Columns Memory | About (muted "Name (type)" or "You") | Updated (relative).
  Search "Search Memories"; add "Add Memory"; remove "Delete Memory" (no confirm); empty "No memories yet. Click + to
  add one."
- When any: danger row "Delete All Memories…" → confirm "Delete All Memories?", "Roci forgets everything it knows
  about you. This can’t be undone.", "Delete All".
- Sheet "Add Memory"/"Edit Memory": "Memory" (3 lines, placeholder "For example: I lead the payments team.", max 500);
  "About" picker You / A Person / An Organization / A Project / An Event / A Topic (you|person|organization|project|
  event|topic); "Name" when not You (placeholder "Priya Raman", max 100); "Pinned" switch. Save needs text (and name
  when not You). Input `{id, text, source (existing or "you"), about {name, entityType} or nil, pinned}`.
- Swift: `getMemoryGraph()`, `saveMemory`, `deleteMemory`, `deleteAllMemories`. Optimistic; edited moves to top.

### Vocabulary
The old app's page; the Mac app's is Speech & Vocabulary (`docs/parity.md` P211, P223–P225).
- Section "Recognition". Footer: language note (if a spoken-language list exists) then "How strongly on-device speech
  recognition favours your terms. Stronger catches more names but can replace words that were said correctly."
  Note: "{model} writes your transcripts in this language and its script." or "{model} doesn't take your device's
  language. Choose the one you speak."
- "Spoken Language" (only with a list: Apple Speech languages or the on-device model's): picker "Automatic ({device
  language})" then languages A–Z → personalization.spokenLanguage (Automatic = unset).
- "Recognition Boost" segmented Off/Light/Normal/Strong (default normal).
- List "Custom Vocabulary", footer "Names and terms Roci should spell your way in transcripts, notes, summaries and
  chat. When the list is long, Roci uses the terms added first." Columns Term | Sounds Like (muted, ", "). Search
  "Search Terms"; add "Add Term"; remove "Remove Term"; empty "No terms yet. Click + to add one."
- Sheet "Add Term"/"Edit Term", footer "Optional. Other spellings speech recognition writes for this term, usually
  noticed in past transcripts. Separate them with commas.": "Term" (placeholder "Context7"), "Sounds Like"
  (placeholder "contact seven, contact7"). Submit "Add"/"Save"; edit has "Delete Term".
- Validation: collapse whitespace; split spellings on commas, drop blanks / the term / case-insensitive repeats.
  Errors "Enter a term.", "“{text}” is longer than 64 characters.", "A term can have at most 16 “sounds like”
  spellings.", "Your vocabulary holds at most 500 terms.", "“{term}” is already in your vocabulary." (rename onto
  another). Adding an existing term merges spellings. Edited keeps position.
- Side effect: push vocabulary + boost to speech recognition at launch and on change. MISSING export
  (`roci_core::transcription::set_vocabulary`; Rust entry uses snake_case `sounds_like`).

### Model Tuning
- States: loading; error "Couldn’t load on-device models"; empty (cpu) "No On-Device Chat Models" / "Download a chat
  model in Providers › On this device, then tune it here."
- Models: on-device chat choices that are ready; first picked.
- Section "Model", footer "Each model keeps its own settings. They apply wherever it writes freely, as in chat;
  replies in a fixed format, like summaries, run to completion. Download chat models in Providers › On this device;
  pick which one Roci uses in Default Models.": row with maker logo, name, chips (size, quant, "{k}K context",
  "Speed-up" when drafts), model picker when > 1.
- Section "How It Writes" (help ⓘ on each, `PC:265-313`): "Style" Precise (temp 0.2, top-p 0.9) / Balanced ({}) /
  Creative (temp 1, top-p 1), "Custom" when none; "Avoid Repeating" Off (1) / Light (1.05) / Strong (1.15)
  (repeat-penalty); "Longest Reply" About 400 words (512) / About 1,500 words (2048) / About 6,000 words (8192) / No
  Limit (−1) (n-predict); "Thinking Budget" (if reasoning) Off (0) / 400 (512) / 750 (1024) / 3,000 (4096) / No
  Limit (−1) (reasoning-budget).
- Section "Memory and Speed", footer "Memory figures are llama.cpp’s own estimate for this model’s conversation memory
  and working space (the model file itself is read from disk as needed).": "Context Size" powers of two 8192…max,
  "{k}K tokens · {size}" (`getModelMemory`) → ctx-size; "Memory Saver" Off (f16) / Half (q8_0) / Quarter (q4_0),
  "{label} · saves {size}" → cache-type-k and -v; "Speed-Up" switch (drafts only; off → spec-type none);
  "On-Device Engine" restart row ("Restart to apply", button "Restart").
- Actions: drill "Advanced" (sheet "Advanced — {model}": sliders Sampling — Temperature 0–2/0.05, Top P 0.05–1/0.05,
  Top K 0–200/1, Min P 0–0.5/0.01; Repeats — Repeat Penalty 1–1.5/0.01, Presence 0–2/0.05, Frequency 0–2/0.05, DRY
  Multiplier 0–2/0.05, Penalties Look Back 0–512/16 tokens; help texts `PC:242-250`); accent "Restore Defaults"
  (disabled without saved keys; writes {}).
- Resolve: user > maker defaults > Roci defaults (ctx-size 16384, n-predict 8192, reasoning-budget 1024).
- Side effect: send resolved tuning + engine to the local server. MISSING exports: `llama_server::configure_server`,
  `is_restart_pending`, `restart_server`.

## MCP Servers (AI group; art `mcp`; only with `capabilities().mcp`)

- States: load error "Could not load MCP config: {error}". Live updates on `AppEvent.mcpServerUpdated`.
- Section "Permissions", footer "When off, each tool asks before it runs. To trust one server, turn on Always Allow
  on its page.": switch "Run tools without asking" → mcpSettings.allowAllTools (false).
- Section "Limits", footer "A tool call stops at the timeout. After the max tool calls, chat stops using tools and
  answers. Longer tool output is cut.": "Tool timeout" 10/30/60/120/300 s ("10 seconds"…"5 minutes", default 30) →
  toolCallTimeoutSeconds; "Max tool calls per turn" 3/5/10/20/50 ("n calls", default 10) → maxToolCalls; "Max output"
  2000/4000/10000/40000/0 ("2,000 characters"…"No limit", default 40000) → maxToolOutputChars. A saved value not in
  the list is added (0 last). Hidden defaults: baseRestartDelayMs 1000, maxRestartDelayMs 30000, backoffMultiplier 2,
  trustedServers [].
- Actions: accent rows "Add Server", "Edit as JSON".
- Section "Servers", footer "Model Context Protocol servers give chat new tools."; empty "No servers yet". Row: server
  icon (its own, dark variant in dark mode, else from name); name; description joined by " · ": stdio "command args…"
  (+ "n env var(s)") or "HTTP {masked url}"/"SSE {masked url}" (+ "n header(s)"); status Connected / Connecting… /
  Stopping… / Offline / Not connected / Off; "Always allowed" (trusted, allowAll off); "Advanced screens"
  (allowScreenCode). Trailing switch "Enable {name}" → active. Tap → edit sheet.
- URL masking: query params api_key, apikey, key, token, secret, password, pwd, auth, authorization, bearer,
  access_token, refresh_token, client_secret, private_key, signature, hash → `******`; unparseable → mask after `?`.
- Add/Edit sheet "Add MCP Server"/"Edit MCP Server"; Save ("Connecting…"); edit has "Delete Server…". Sections:
  "Server" (Name, Transport Command (stdio) / HTTP / SSE); "Connection" (stdio: Command, drill Arguments, drill
  Environment; remote: URL, drill Headers; save error in footer); "Options" (Connect Timeout Default/5/10/30 s/1 min
  for remote; "Always Allow" (disabled on when allowAll); "Allow Advanced Screens" — on confirms: "Allow advanced
  screens for {name}?", "Some screens, like 3D maps, run code they write as they go. This lets this server's screens
  do that. They still can't reach Roci, your files, or any website the server didn't list. Only turn this on for
  servers you trust.", "Allow"); drill "Paste JSON"/"Edit as JSON".
- Entry lists: Arguments ("Add Argument"/"Argument"/"Delete Argument"/"No arguments"), Environment ("Add Variable"/
  "Variable"/"Delete Variable"/"No variables"; values hidden), Headers ("Add Header"/"Header"/"Delete Header"/"No
  headers"; values hidden).
- Delete confirm: `Delete "{name}"?`, "The server is disconnected and its configuration removed.", "Delete".
- JSON sheets: per-server (placeholder `{ "server-name": { "type": "http", "url": "https://…" } }`; errors "Expected a
  JSON object of servers.", "Wrap the config in its server name: { "my-server": { "command": … } }", "Every server
  needs a non-empty name.", `"{name}" must be an object.`, `"{name}" has unknown type "{type}" (use stdio, http, or
  sse).`; url-only → http) and whole config "Edit all MCP servers as JSON" (errors "Expected a JSON object.",
  `"mcpServers" must be an object.`). Parse failure "Invalid JSON: {message}".
- Reconfigure: stop affected connected servers; start affected active ones (failure → save active:false, collect
  "name: error"); save whole config; throw joined failures; refresh.
- Swift: `readMcpConfig`/`saveMcpConfig` (JSON text), `startMcpServer(name:entry:)`, `stopMcpServer`,
  `listMcpServers` (connected set + icons), `trustMcpServer` (add only; untrust via saving config). Network: app's
  NetworkMonitor.
