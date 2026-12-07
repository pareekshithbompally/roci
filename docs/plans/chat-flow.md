# Chat flow: from question to finished reply, on every provider

Date: 2026-12-08. Owner approved all ten fixes of `docs/investigations/chat-plumbing-audit.md`, in tranches.
Rule for every tranche: Rust owns data and rules, Swift words and layout; one path per concern; no constants in views
(tokens in `UI/Theme`, tunables in Rust settings or one named constant per module); each tranche leaves the tree green
(`cd app && swift test`, `cargo test` for the crates touched, `scripts/audit-design.sh lint`, `scripts/build-macos.sh`).

## Tranches at a glance

| T | Name | Audit items | Builds on | Gives the next |
|---|---|---|---|---|
| 1 | One reply, one contract | 1, 5, 9 (parts and meta), 10 (stopped tools, rename event) | — | Stable reply ids, typed parts, terminal events after save: every later UI change edits one reply in place |
| 2 | Gliding text | 4 | T1 (stable live reply) | One live-reply store and reveal clock that progress, pending tools and errors (T4, T5) render through |
| 3 | Providers and structured output | 2, 3 (+ R3, R5) | T1 (typed `Finished`) | Ollama on rig's own client; one structured path; a finish reason T5 can word |
| 4 | No silent waits | 6 | T1 events, T2 header | Progress, speed and pending-tool events on the one event path; the unused callback path deleted |
| 5 | Approvals and errors | 7, 8, 9 (proposals) | T1–T4 | Typed approvals and errors, each shown in the reply |
| 6 | Last contract and data fixes | 9 (rest), 10 (rest) | all | No JSON parsing left in Swift; reminders scheduled; duplicates removed |

The owner's top three (items 1, 4, then 2 + 3) are tranches 1, 2 and 3, in that order, because each needs the one before.

---

## Tranche 1: one reply, one contract

**Goal.** A reply is one object from Send to saved: same ids, same parts live and after reload, ended by an event sent
only after it is saved. The first message never rebuilds the chat.

**Rust (`crates/api`)**
1. `ChatStream` exposes `question_id()` and `reply_id()`; both exist already (`post_question`, `reply_id`).
2. One reader of stored parts, `crates/api/src/chat_parts.rs`: `MessagePart` (text, reasoning, tool call, source, file,
   mentions) and `ToolCallPart { id, name, input_json, state, output }` with `ToolState` (running, done, failed,
   stopped). It skips `step-start`, reads the AI SDK states including legacy `output-error` / `output-denied`, and is the
   only place parts are read. `get_chat` returns messages with typed parts, suggestions, usage, `is_error`, provider and
   model (no `data` JSON for the chat screen).
3. Terminal events, each sent after `save_chat` returns: `Finished { message, usage }`, `Stopped { message }`,
   `Failed { error, message }`. `message` is the saved reply as `get_chat` would return it, so live equals saved.
4. A failed reply keeps its parts and adds its error (`isError`, error text) instead of replacing them.
5. On stop, unfinished tool calls are saved as stopped (`output-error` with the stop marker), never as running.
6. `ToolCallFinished` carries typed `ToolResultMeta` (citations, image, view, meetings) instead of `result_json`.
7. Renaming a chat (AI title) sends `ChatSaved`, so the sidebar updates whatever follow-ups do.

**FFI (`crates/ffi`)**: mirrors of `MessagePart`, `ToolCallPart`, `ToolState`, `ToolResultMeta` and its parts, the new
events; `ChatStream.question_id()`, `reply_id()`. ADR 0017 amended: stored message data crosses typed (ADR 0015 storage
unchanged).

**Swift**
- Client: `ChatEvent`, `ChatMessage` and `ChatReply` (ids, `stop()`) typed from the FFI; `ChatPart.parse`,
  `ChatMessage+Content` JSON reading and `ToolResultMeta.decode` deleted; `MockClient` produces the same shapes.
- `ChatViewModel`: question and reply take the stream's ids at once; no reload after a reply; the terminal event's
  message replaces the reply in place; Stop asks the stream to stop and keeps reading until `Stopped`; `ChatSaved` merges
  by id (suggestions, title) without replacing views; MCP approvals cleared when the reply ends.
- Views: steps keyed by tool-call id (text and reasoning by their position, now the same live and saved);
  `MessageView` gets `isLast` and `suggestions` as values (only the live reply redraws); a failed reply shows its work,
  then its `FailureNote`, live and reloaded alike.
- Shell: a chat view's identity is its view model, so a draft becoming a saved chat keeps its view; the view model
  subscribes to events before loading models.

**Tests** (docs/testing.md): R1 table test of the parts reader (step-start skipped, legacy states, stopped tools). R3
`stream_chat` ends with `Finished` / `Stopped` / `Failed` carrying a message equal to `get_chat`'s (the live = saved
invariant). S1: the reply keeps its id from first event to finished; Stop keeps the partial reply. Swift tests of JSON
part parsing are deleted with the parser.

**Done when** opening a thinking section during a reply leaves it open after the reply finishes; Stop never loses or
repeats text; a failed reply looks the same before and after reopening the chat; the first message glides without a
rebuild.

---

## Tranche 2: gliding text

**Goal.** Text arrives at one steady, readable speed on every provider, word by word, new words fading in.

- **Swift owns pacing, in one place.** `LiveReply` (`@Observable`, Features/Chat) holds the arrived and shown text of the
  one streaming reply; only its view observes it. A reveal clock on the display (`TimelineView(.animation)`, paused when
  nothing waits) advances the shown cursor by `rate × frame time`.
- **Adaptive rate**, tokens in `Motion.reveal`: target lag behind arrived text, rest and ceiling rates, catch-up ceiling
  past a backlog, finish-within on `Finished`. Big chunks spread evenly, fast models are capped, slow ones never stall.
- **Word boundaries**: show up to the last space before the cursor; hold an unclosed `**`, backtick or `[` briefly.
- **Fade-in**: a kit `TextRenderer` fades newly shown runs (marked with a custom text attribute); Reduce Motion reveals
  whole sentences with no fade. APIs checked against Apple's docs before use.
- **Incremental markdown**: `MarkdownDocument` keeps closed blocks and re-parses only the open tail; `MarkdownView` takes
  blocks.
- **Rust** sends deltas as they come (no holding); `Finished` stays after the save (T1), and the reveal finishes on its
  own clock, so the save never shows as a stall.
- **Tests**: S1 pacing rule with an injected clock (rate bounded, never stalls, finishes within its token). Kit previews
  for the renderer.

## Tranche 3: providers and structured output

- **Ollama on rig's native client** (local and Remote): JSON schema as `format`, `think` from the thinking level,
  `<think>` split out of text, `num_ctx` from the resolved context window. rig's `OPENROUTER` and `LLAMACPP` dialects for
  those servers. Routing by server app in `providers.rs`, one table.
- **One structured path**: titles, follow-ups and meeting analysis all call `generate_structured`: tolerant JSON read
  (fences, prose), schema validation, rig's prompted output mode for providers that ignore schemas, one retry on bad
  JSON. Ollama Remote marked as ignoring schemas.
- **Tests**: R1 tolerant-read table; routing table; retry-once on a malformed mock reply.
- **Done 2026-12-08, decisions:** the final step keeps advertising its tools (with none, Rig rewrites the history's tool
  calls as text for every provider, flattening it and breaking Anthropic's cache; the Ollama problem it was for was only
  inferred). `num_ctx` is not set (the full window could exhaust a Mac's memory; set it per request if long Ollama
  chats lose their instructions in testing). The cut-off reply (finish reason) moves to T5. `agent::TokenUsage` is now
  the providers' one type (part of T6's duplicates).

## Tranche 4: no silent waits

- Rust: `ChatEvent::Progress { stage, percent, seconds_left }`, `Generation { tokens, tokens_per_second }`,
  `ToolCallPending { call_id, tool_name }` (from rig's tool-call `Start`), all on the one event path; the unused
  `AgentCallbacks` tool hooks and the duplicate usage/progress types deleted.
- Swift: the reply header shows the stage and a `ProgressRing` before the first word; a pending tool row shimmers
  "Preparing…" until it runs.
- Tests: R3 progress reaches the stream from a stub llama-server payload.

## Tranche 5: approvals and errors

- MCP approval requests carry the chat and tool-call ids; a timeout from MCP settings (setting with a default, not a
  literal) denies; stop or timeout sends `McpApprovalWithdrawn`; the server's name is in `ToolResultMeta` and the started
  event. Swift filters by chat, clears on withdrawn, titles the row "Waiting for approval", animates banners.
- To-do and memory proposals cross as a typed `Proposal`; the card keeps saving / saved / failed states and shows the
  action kind and reminder.
- Errors: chat failures go through `to_ai_error` (auth, rate limit, overflow keep their kind); the empty-reply and
  length-cut cases are reason codes; Swift words them and offers the recovery (open the right Settings pane).
- Tests: R1 error mapping table; R3 approval timeout denies and withdraws; S1 approval filtered by chat.

## Tranche 6: last contract and data fixes

- To-do reminders scheduled on approve (chat and MCP server paths).
- MCP: tool names namespaced by server; image and audio results kept as meta.
- OpenAI citation cleaning moved into its adapter; ADR note that in-process llama.cpp has thinking off.
- Any JSON still decoded in Swift for chat is gone (grep gate in the review).
- Tests: R2 approve with reminder schedules it.
