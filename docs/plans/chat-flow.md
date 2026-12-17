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

**Done 2026-12-08, measured from Claude's desktop app.** A paced reveal (too fast, then a burst, then flickering lists)
and OpenCode's unpaced one (jarring) both failed live. A screen recording of Claude's app streaming a long reply,
read frame by frame at 30 and 60 fps, showed:

- **Chunks on an even beat:** whatever has arrived is released about every 100 ms (3, 3, 3, 4, 2, 4 frames apart at
  30 fps), 1 to 7 words at a time. It is not slowed: about 150 to 200 characters a second, the model's speed.
- **An even fade:** a chunk appears at about 14% brightness and brightens by the same step each frame to full in about
  300 ms, so about three chunks are fading at once (newest faint, then grey, then white): the glide.

Built as `LiveReply` (release on `Motion.Reveal.chunkInterval` 0.1 s, to the last whole word) and `RevealFade`
(`fadeFrom` 0.15 to full over `fadeDuration` 0.3 s, linear). Kept from OpenCode: only the text being written fades (a
list's last item, never earlier items or markers), finished blocks parse once, open `**` and backticks are healed.
Reduce Motion: no fade. The demo (`--mock`) streams at about 220 characters a second.

**Replaced 2026-12-17: whole lines, swept in.** Adding words to a line already on screen lays it out again on every beat,
so lines wrapped again and the reply jumped. A line (a paragraph, a list item, a line of code) now waits until it is
whole, is laid out once, and its words are swept in (`Motion.Reveal.sweepRate`, `rise`, `riseDuration`). A model that
pauses mid-line for `lineRest` shows what it has. Formulas wait until whole; tables grow by whole rows.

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

Done 2026-12-08 (f7122530 Rust, 479a7505 Swift). Also: a run with a stopped call says Stopped instead of the finished
calls' time (the "1ms" on the stopped Gemini reply was `tool_search`'s real time).

Found (2026-12-08):
- `AgentCallbacks` has no implementer, and `RawChunkReader` was never set.
- The llama-server chunk readers can't work: rig 0.47 decodes llama-server's chunks as ordinary chat chunks and drops
  their `prompt_progress` and `timings` fields. It hands through only frames it doesn't recognise (`driver.rs:608`).
- The progress types exist twice (`agent::StreamProgress`, `providers::StreamProgress`, and `GenerationStats` twice).
- Chat learns that a model is loading from a global app event.
- A provider that never answers spins forever (Gemini sat silent for 40 s before its first byte).

### Schematic

```
provider ──► ai::stream_chat (EventMapper)            one event path; no callbacks
               Text / Reasoning / ToolCall* / Sources   (as today)
               ToolCallPreparing{tool_name}            ◄ rig Start{kind: ToolCall}
               Finished{…, tokens_per_second}          ◄ output tokens ÷ seconds the model spent streaming
                                                          (summed per model turn, tool time excluded)

local load ──► api LoadWatch (from the resolved model; the one on-device branch, where `served` is decided today)
               Server   : llama_server::follow_model_load  ─► Progress{stage, percent}
               InProcess: engine ModelLoadStarted/Changed    ─► Progress{LoadingWeights, None} … resumed

api reply loop: select! { agent event | load progress | answer limit | cancel }
               silence limit (SILENCE_LIMIT, 60 s): silence while waiting on the provider; any item resets
               it; paused while a tool runs or the in-process engine loads ─► Error::Silent{provider, seconds}
               ─► ChatEvent::Progress / ToolCallPreparing (live only, never saved)
               ─► reply metadata.tokensPerSecond (saved) ─► ChatMessageView.tokens_per_second

Swift: ChatEvent ─► LiveReply.stage (progress) and .preparing (tool names)
       ReplyView header: "Loading model 40%" + ProgressRing │ "Waiting for Gemini · 12s" (Swift's clock) │ model title
       ActivityRun: "Preparing <tool>…" shimmer row until that call's ToolCall arrives
       ReplyActionBar details: "45 tok/s" beside the tokens
```

### Removed

`AgentCallbacks`, `NoCallbacks`, `ToolCallUpdate`, `RawChunkReader`, `ChatRequest.callbacks` / `raw_reader`,
`read_prompt_progress`, `read_generation_stats`, `agent::{StreamProgress, ProgressStage, GenerationStats}`,
`providers::GenerationStats`, the unused `LoadingCatalog` / `ReadingPrompt` stages and `seconds_left`, and the chat's
global `loadingModel`.

### Tests (minimal)

- R: a rig tool-call `Start` becomes `ToolCallPreparing`.
- R: the answer limit fails a silent reply with `provider_silent`, and doesn't fire while a tool runs (paused tokio time).
- S: `Progress` and `ToolCallPreparing` set `LiveReply`, and the saved speed reaches the turn.

## Tranche 5: approvals and errors

Found (2026-12-08):
- **The 02:41 "MCP hang" was the approval, not the call.** Each MCP call is already capped at 30 s
  (`McpSettings.tool_call_timeout_seconds`, `client.rs:354`). The approval gate runs before that, inside the tool, and
  waits with no limit (`mcp.rs:172`, `answered.await`).
- **MCP approvals are a global app event** (`ApiEvent::McpApprovalRequested`). Any streaming chat takes them
  (`ChatViewModel.swift:427`), so nothing ties a request to its chat. `call_id` is a fresh UUID unrelated to the tool row,
  and a stopped reply leaves its entry in `McpApprovals.waiting` forever.
- **Proposals are a global event with JSON** (`ApprovalRequest.proposal_json`), decoded in Swift (`Proposal.swift:39`).
  A waiting card is lost when the chat is reopened: the waiting list is in memory and no read of the chat lists it.
- **Two error mappers.** `to_ai_error` (statuses: auth, rate limit, overflow) isn't used by the chat. The chat's
  `map_prompt_error` turns every provider failure into `Provider(text)`. A rate limit has no kind of its own, an empty
  reply is free text, and a reply cut at the length limit looks finished.
- **A failed reply crosses as a string** (`ChatMessageView.error`). Its code and recovery are lost, so the reply can't
  offer the fix, even though Swift's `ClientError` already carries code, text and `Recovery`.

### Schematic

```
                ┌──────────────── one reply stream (T1/T4 path) ────────────────┐
ai McpAgentTool ─ gate.allow_call ─► ReplyAsker (per reply, api) ─► ChatEvent::ApprovalNeeded{call_id, server, tool, args}
                                     │  waits: answer │ APPROVAL_LIMIT (McpSettings.approval_timeout_seconds, default) │ drop
                                     └─► answered ─► Allow/AllowAlways/Deny
                                         timed out / reply stopped (drop guard) ─► Deny + ChatEvent::ApprovalWithdrawn{call_id, reason}
ai suggest_* ─ ToolContext.approval ─► ChatApprovals (global registry; answers can come after the reply)
                                     └─► ChatEvent::Proposed{approval_id, proposal: Proposal}   (typed, no JSON)
                                         ChatThread.waiting_proposals  (a reopened chat still shows its cards)

errors: rig PromptError ─► map_prompt_error ─► to_ai_error (one mapper) ─► ai::Error
        kinds: Unauthorized │ RateLimited │ ContextTooLong │ Silent (T4) │ EmptyReply{reason} │ Provider │ Network
        saved reply: metadata {errorCode, error, recovery} ─► ChatMessageView.error: ApiError (code, message, recovery)
        cut-off:     Finished + finishReason "length"     ─► ChatMessageView.cut_off: bool

Swift: ChatEvent ─► ChatViewModel (scoped by the stream it came on; no global approval events read)
       McpApprovalBanner: shows for its call; withdrawn clears it; the tool row reads "Waiting for approval"
       ProposalCard: typed Proposal; saving / saved / failed from answerApproval's outcome; kind and reminder shown
       FailureNote(ClientError): the words for its code + the recovery button (openSettings(pane), retry)
       cut-off: a note under the reply ("Stopped at the length limit")
```

### Decisions (2026-12-09)

- **Errors:** `map_prompt_error` hands provider failures to `to_ai_error`. New kinds: `RateLimited` (`rate_limited`, Retry)
  and `EmptyReply { reason }` (`empty_reply`). A failed reply saves `errorCode` and `recovery` beside `error`;
  `ChatMessageView.error` becomes an `ApiError`, so Swift gets a `ClientError` and words it by code, with the recovery as
  a button (open the right Settings pane, or retry the question). A reply cut at the length limit saves
  `lengthLimitReached` and shows the same note and Continue as a reply that spent its tool calls.
- **MCP approvals:** a per-reply `ReplyApprover` (api) asks on the reply's stream (`ChatEvent::ApprovalNeeded`), waits
  at most `McpSettings.approval_timeout_seconds` (default 120), and on timeout or when the reply stops denies and sends
  `ChatEvent::ApprovalWithdrawn`. The banner is the composer's; the tool row stays "running" (no pairing by name). The
  answer path (`answer_mcp_approval`) is unchanged.
- **Proposals:** a per-reply `ReplyApproval` wraps the global `ChatApprovals` (answers can come after the reply) and
  sends `ChatEvent::Proposed { approval_id, proposal }` typed (`Proposal` mirrored through the FFI). `ChatThread`
  lists the chat's waiting proposals. Swift's card keeps saving / saved / failed from `answerApproval`.

### Removed

`ApiEvent::McpApprovalRequested`, `ApiEvent::ApprovalRequested`, the global `McpApprovals` registry, the Swift
`Proposal` JSON decoding, `ApprovalRequest.proposal_json`, the chat's own status mapping in `map_prompt_error`, and
Swift's `mcpApprovals where isStreaming`.

### Order

1. Errors: one mapper, new kinds, the typed saved error, cut-off (Rust, then Swift `FailureNote` with recovery).
2. MCP approvals on the reply stream, with limit and withdraw.
3. Proposals typed on the reply stream, and listed with the chat.

### Tests (minimal)

- R: status table through the chat path (401, 429, overflow, empty, length cut) gives the right code and recovery.
- R: an unanswered approval denies after the limit and sends `ApprovalWithdrawn`; dropping the reply withdraws it too.
- R: a reopened chat lists its waiting proposals.
- S: a withdrawn approval clears its banner; a failed reply shows its recovery button.

## Tranche 6: last contract and data fixes

### Decisions (2026-12-09)

| # | Change | Owner | Reuses |
|---|---|---|---|
| 1 | **To-do reminders fire.** Approving a chat card and the MCP server's commit both schedule the reminder. One `TodoReminders` (api) implements `ScheduleReminder` on the notifications and the reminders table, the body of today's `schedule_todo_reminder`, which becomes a call to it. | Rust | `ScheduleReminder`, `commit_todo_change`, `schedule_notice` |
| 2 | **Tool activity from Rust.** Each `ToolCallPart` carries `activity { key, subject }`: the action (`find.meetings`, `read.document`, `web_search`, `mcp`) and what it worked on (the query, the meeting or document title, the MCP server). Swift words the key and drops all argument and output parsing (`ToolCall.input`, `ToolCallTitle.key/detail/header`). | Rust decides, Swift words | the parts reader (`chat_parts.rs`) |
| 3 | **MCP server on every MCP call.** `ToolResultMeta.server` and the started call carry the server name; the title shows `server · tool` without parsing names. | Rust | `ToolResultMeta` |
| 4 | **MCP names unique.** Two servers with the same tool name: the later one is sent as `server_tool` (model-safe characters); unique names stay as they are, so saved chats keep reading. | Rust | `load_mcp_tools` |
| 5 | **MCP images kept.** An MCP result's image is saved as an asset and set as `ToolResultMeta.image`, as `generate_image`'s is. | Rust | the asset writer `generate_image` uses |
| 6 | **Pretty output in Rust.** A tool's arguments and JSON output come pretty-printed in the part (`ToolOutput.pretty`), so Swift shows text and parses none. | Rust | `serde_json::to_string_pretty` |
| 7 | **No chat JSON decoded in Swift.** Grep gate in the audit: `JSONDecoder` / `JSONSerialization` under `Features/Chat` and the chat client models is gone. | Swift | — |
| 8 | ADR note: the in-process llama.cpp engine runs with thinking off. OpenAI citation cleaning stays where it is (the loop's `CitationFilter`); moving it into the adapter is a refactor with no user effect, so it is left. | docs | — |

Tests (minimal): R approving a to-do with a reminder schedules it; R a part's activity for `find` with a query and for an MCP call.

Done 2026-12-09 (with T5). As built:
- #3: the MCP server is saved on the call's part when it starts (`PartsBuilder` reads it from the tool's `source()`),
  not on `ToolResultMeta`: one place, and the running row has it too.
- #6: the output's `content` comes indented and the arguments come as `ToolCallPart.arguments` (name, text); no
  separate `pretty` field. `input_json` stays on the API type for the CLI only.
- #7: no `JSONDecoder` / `JSONSerialization` under `Features/Chat`; the two left in `Client/Models` are meeting models
  (`SummaryContent`, `TranscriptSegment`), outside this plan.
- T5 audit fixes: a failed commit keeps the card waiting, a reminder that can't be set doesn't fail the saved to-do,
  waiting cards keep their order, `about` crosses as name and kind.
- Final audit: a failed reply crosses with the same error live and reloaded (`describe_reply_failure`, once);
  `ToolCallPreparing` carries its activity too (Swift lists no provider tool names); a read's title comes from its
  citations, not from its output's text; a proposal's kind and action are enums and its reminder a time (`reminder_at`).
- An MCP call waiting for permission says so on its row ("Waiting for Approval"): the approval carries the row's tool
  name (`offered_as`, unique in a reply). Rig doesn't hand a tool its call id, so the name is the link.

## Audit follow-ups (2026-12-08)

An audit of this session's chat work fixed the bugs and duplication in one pass (suggestions on the reply's own stream,
text after a web source shown live, reloads keeping unsaved turns, the demo's Stop, one event-to-parts fold, one
clipboard helper, coloured code cached). Left, each structural, none a bug users hit today:

- **Done 2026-12-08:** `LiveReply` keeps its own beat; healing lives in `MarkdownDocument`; `QuestionView` and
  `ReplyView` take values; `CappedScroll` is a kit component; only the paragraph being written redraws per frame, and
  the working light and shimmer are endless SwiftUI animations (the flicker).
- **Fade by glyph, not source character.** Ages count markdown source characters (`**`, link targets), so the fade lands
  a few letters off near them. Mark new text with a custom `TextAttribute` and read it in `RevealFade`.
- **Snapshots follow the system appearance.** The suite renders in whatever mode the Mac is in, so its references only
  match in the mode they were recorded in; previews should set their appearance.
- **One server-app lookup.** "Ollama ignores schemas" is decided by `ollama::serves` and the registry's flag; routing,
  dialect and schema handling should read one `server_app(of:)`.
- **Tool rules to Rust** (T6): titles, MCP server names and pretty output come from Rust, not parsed in Swift.
