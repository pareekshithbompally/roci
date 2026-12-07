# Chat plumbing audit: providers, rig, tools, streaming, UI flow

Date: 2026-12-07. Read-only audit of the path from a question to a finished reply, across providers. Four parallel
audits, one per group (providers and rig, tools and MCP, the streaming pipe, the UI flow). I checked their main claims in
the code myself (marked ✓). Items marked INFERRED come from reading the code; nobody ran or profiled them.

## The ranked fix list

| # | Fix | Why it matters to the user | Owner | Evidence |
|---|---|---|---|---|
| 1 | **One reply from first token to saved.** Rust returns the question and reply ids when the stream opens, sends `Stopped` or `Finished` only after the save, and saves a failed reply with its parts plus the error. Swift keeps those ids, merges the saved metadata instead of reloading the chat, and keys steps by the tool-call id or a step id (not part position). | When a reply finishes, both messages are rebuilt and any thinking or tool section the user opened snaps shut. On Stop the partial reply can vanish or its tail can duplicate. A failed reply loses its tool calls once reloaded. | Rust + Swift | ✓ `ChatViewModel.swift:192` (reload); ✓ `chat.rs:868,875` (`step-start` shifts keys); ✓ `chat.rs:1049-1055` (failed reply saves only text); `ChatView.swift:93` (ForEach by id) |
| 2 | **Ollama on rig's own Ollama client.** Route `ollama` (local and Remote) through rig's native Ollama provider: schema as `format`, `think` control, `<think>` split from text, `num_ctx`. | Ollama gets the weakest JSON enforcement, thinking leaks into answers as raw tags, and (INFERRED) long prompts are cut silently at Ollama's default context, losing the instructions. | Rust (provider adapter) | ✓ `providers/openai_compatible.rs:28-45` (one generic dialect for all servers); ✓ rig-core 0.47.1 ships `providers/ollama` |
| 3 | **One structured-output path.** Titles and follow-ups go through `generate_structured` like analysis does. Always read JSON tolerant of prose and fences, then validate. For providers that ignore schemas, use rig's prompted output mode with one retry. Mark Ollama Remote as ignoring schemas. | On Ollama the chat keeps its draft title and shows no suggestions; the failure is only logged. LM Studio, vLLM and cloud models that fence their JSON fail meeting analysis. A regression from the TS app, which prompted the schema for every Ollama call. | Rust (structured layer) | ✓ `agent/extras.rs:97-100` (bare rig agent, no schema in prompt); `structured.rs:137,150` (strict read, no retry); `sources.rs:227,313-318` |
| 4 | **Gliding text.** One reveal clock in Swift on the display (`TimelineView(.animation)`), an adaptive rate that targets ~300 ms behind what has arrived with a capped speed, reveal at word boundaries, hold open markdown marks, finish smoothly over ≤600 ms, and fade new words in with `TextRenderer` (instant under Reduce Motion). Parse markdown incrementally (only the open tail block). Only the live reply redraws each frame. Rust sends deltas promptly and `Finished` before the save. | Today the speed follows the backlog: a big chunk jumps then eases, fast models read too fast, and gaps stall. Words appear half-typed and `**` flashes before turning bold. Every finished reply re-parses its markdown on each frame, so long chats lag. | Swift (pacing, text), Rust (delivery) | ✓ `ChatViewModel.swift:232` (`waiting / 8` per frame), `:210` (`Task.sleep`), ✓ `MessageView.swift:107` (every message reads `model.turns`: my regression from 774ed118) |
| 5 | **The first message keeps its chat.** Keep one view identity from draft to saved chat, add the composer glide, and subscribe to events before loading models. | The first reply rebuilds the whole chat mid-stream: the glide is cut and events sent in that window (model loading, an MCP approval) can be lost (INFERRED). | Swift | ✓ `ShellView.swift:84-86` (`.id("new-chat")` → `.id(id)`), `ShellViewModel.swift:90` |
| 6 | **No silent waits.** Send progress and speed before the first token (model loading, reading the prompt: percent, seconds left) and a "preparing tool" event when a tool call starts streaming its arguments. Swift shows them in the reply header and as a pending tool row. | Local models sit on "Working…" with no progress; a long chart call shows nothing for seconds. The TS app showed the stage and percent. | Rust events + Swift header | `loop.rs:805` (tool `Start`/`Arguments` dropped), `loop.rs:807-814` and `agent.rs:87-138` (progress read but never wired into chat events) |
| 7 | **MCP approvals that can't hang.** Add the session and tool-call ids to the request, deny on timeout, send a "withdrawn" event on stop, clear the banner, title the row "Waiting for approval", name the MCP server in tool rows. | A prompt can wait forever, shows in every streaming window, and stays after Stop (Allow then does nothing). MCP calls show as "Used tool_x" with a globe. | Rust + Swift | ✓ `api/src/mcp.rs:150-160` (no timeout, entry never removed), `mcp/tools.rs:76-84`, `ToolCallTitle.swift:44-46` |
| 8 | **Typed errors, shown as the reply.** Chat errors go through `to_ai_error` (auth, rate limit, context overflow keep their kind); the empty-reply message becomes a reason code; Swift shows a failure as the reply, the same live and after reload. | 401, 429 and overflow arrive as a generic provider error, so the app can't point at the right Settings pane. Live, an error is a red line under the chat; after reload it is a reply. | Rust + Swift | ✓ `loop.rs:699-711` (`map_prompt_error` skips `to_ai_error`), `loop.rs:714-728` (English from Rust) |
| 9 | **One typed contract across the FFI.** Rust parses stored parts and sends typed parts, `ToolResultMeta` and `Proposal` records; Swift stops decoding raw JSON (`meta(fromResult:)`, `ChatPart` parsing, titles read from tool text). Delete the unused `AgentCallbacks` path and the duplicated usage/progress types. | Today a shape change silently drops a chart, citations or a card. Code quality: two tool-event paths, two sets of types. | Rust/FFI, then Swift | `ChatViewModel.swift:297-302`, `ChatPart.swift:17-58`, `ToolCallTitle.swift:83-118`, `agent.rs:19-123` vs `providers.rs:165-250` |
| 10 | **Data bugs.** Schedule to-do reminders on approve; send an event when the AI renames a chat; save unfinished tool calls as stopped (not running). | Reminders the user approved never fire. The AI title appears only if follow-ups were saved after it. A stopped reply reloads with a tool row spinning forever. | Rust | ✓ `approvals.rs:57` (`commit_todo_change(.., None)`), `core/sessions/chats.rs:177`, `chat.rs:1040-1047` |

Suggested order: 1 and 5 together (identity), then 4 (pacing), then 2 and 3 (Ollama and structured output), then 6, 7,
8, then 9 and 10. Items 1, 5 and 4 are what the owner feels most in every reply; 2 and 3 are what breaks Ollama.

## What is solid

- The chat loop runs on rig-agent's runner and plugs in through its hooks (ADR 0013); it does not re-implement the loop.
- Reasoning deltas, tool-call ids and usage come from rig's types; every OpenAI-style server is asked for usage.
- Tools are offered only when the model profile says the model can use them; nothing fakes tool use by prompting.
- One bridge runs every tool (time limits, truncation, errors as results the model reads).
- MCP on rig-rmcp keeps tool lists current; reconnects, backoff and cleanup are in place.
- Events reach Swift in order through one channel; tools and sources stay in order with the revealed text.

## Details by group

### Providers and rig

| id | sev | finding | evidence |
|---|---|---|---|
| P1 | blocker | Ollama, LM Studio, vLLM, Jan, OpenRouter and user llama.cpp servers all use one generic OpenAI-compatible dialect; rig's native Ollama client and its `OLLAMA`, `OPENROUTER`, `LLAMACPP` dialects are unused | `openai_compatible.rs:28-61`; rig `providers/ollama`, `openai/wire/dialects.rs` |
| P2 | major, INFERRED | Ollama's `/v1` route can't take `num_ctx`; Ollama's default context may cut long prompts | rig `wire/chat.rs:650-660`; `analysis.rs:222-232` |
| S1 | blocker | Titles and follow-ups use a bare rig agent: no schema in the prompt, no `ignores_schema`, no settings; failure only logged | `extras.rs:97-116`; `api/chat.rs:606,1095` |
| S2 | major | Three JSON readers (rig `json_in_text`, strict `trim()`, rig-agent validation) | `structured.rs:137` |
| S3 | major | Ollama Remote not marked as ignoring schemas | `sources.rs:68,227,313-318` |
| S4 | major | No retry on bad JSON; extras' `max_turns` is 1 so rig's re-prompt can't fire | `structured.rs:150`; rig-agent `completion.rs:278` |
| R1 | major | Chat errors skip `to_ai_error` | `loop.rs:699-711` |
| R2 | major | Tool-call `Start`/`Arguments` dropped | `loop.rs:805` |
| R3 | major, INFERRED | Final "answer now" step still sends tools; Ollama ignores `tool_choice` | `step_guard.rs:84-95`, `loop.rs:959` |
| R4 | minor | Empty-reply text written in Rust (ADR 0007) | `loop.rs:714-728` |
| R5 | minor | `FinishReason::Length` lost when the reply isn't empty: a cut-off answer is saved as complete | `loop.rs` |
| R6 | minor | OpenAI citation-marker cleaning lives in the loop, not the adapter | `citations.rs`, `loop.rs:770-776` |
| R7 | minor | Duplicate `TokenUsage`/`StreamProgress`/`GenerationStats`; two tool-reporting channels | `agent.rs:19-123`, `providers.rs:165-250` |
| L1 | minor | In-process llama.cpp has thinking off by design: record it in an ADR | `llama_shim.cpp:110-111` |

### Tools and MCP

| id | sev | finding | evidence |
|---|---|---|---|
| F1 | major | Failed reply saved as error text only | `chat.rs:1049-1055` |
| F2 | major | Stopped calls saved as `input-available` → spinner forever; legacy `output-error`/`output-denied` not parsed | `chat.rs:1040-1047`, `ChatPart.swift:51` |
| F3 | major | To-do reminders never scheduled | `approvals.rs:57`, `api/src/mcp.rs:95` |
| F4 | major | MCP approval: no session id, no timeout, not filtered by session | `mcp/tools.rs:76-84`, `api/src/mcp.rs:152-160`, `ChatViewModel.swift:431` |
| F5 | minor | Stale approval after Stop; waiting map leaks | `api/src/mcp.rs:155` |
| F6 | minor | MCP server never named in rows | `ToolCallTitle.swift:44-46`, `mcp/tools.rs:104` |
| F7–F8 | minor | Meta, proposals and parts cross the FFI as JSON; Swift re-declares and parses | `ffi/types/chat.rs:113,227`, `ChatPart.swift`, `ToolCallTitle.swift:83-118` |
| F9–F10 | minor | Proposal card has no saving/saved/error state; ignores `done` and reminders | `ChatViewModel.swift:407-414`, `ApprovalCard.swift:49-68` |
| F12 | minor | `AgentCallbacks` wired nowhere | `agent.rs:87-138` |
| F13 | minor | MCP images become `[image: mime]`; tool names from two servers collide and both are dropped | `mcp/client.rs:760-785` |
| — | note | rig-agent emits tool results once the whole batch settles: a call beside a pending MCP approval spins until the user answers; `execution_ms` includes approval time | rig-agent `streaming.rs:109-113`, `tools.rs:404` |

### Streaming pipe

| # | sev | finding | evidence |
|---|---|---|---|
| 1 | high | Reveal is `max(2, waiting/8)` per frame: speed follows the backlog, no cap, ~128 ms lag at steady state, 125 chars/s floor | `ChatViewModel.swift:232,59-61` |
| 2 | med | `Task.sleep(16ms)`, not the display clock (INFERRED judder; 60 Hz on 120 Hz screens) | `:210,217` |
| 3 | med | Cuts mid-word; markdown marks flash | `:239` |
| 4 | high | Each frame invalidates every message (they read `model.turns`) and re-parses all visible markdown (INFERRED cost) | `:257`, `MessageView.swift:107`, `MarkdownView.swift:10-12` |
| 5 | med | Markdown parse never incremental; partial tables change shape mid-stream | `MarkdownBlock.swift:16` |
| 8 | med | Stop: backlog dumped at once, reload races the save (INFERRED) | `:176,191-192,217` |
| 9 | low | Swift's `AsyncThrowingStream` is unbounded, so Rust's 256-event backpressure never applies; one FFI hop per delta | `LocalClient.swift:70-95` |
| 11 | low | `Finished` sent after the DB save | `chat.rs` ~1065-1088 |

The TS app had no pacing either: it only merged updates into one render per frame (`streamingStore.ts:34-37`), so screen
speed was arrival speed, which is the jarring-or-too-fast feel the owner remembers.

### UI flow (stage by stage)

| stage | gap | sev |
|---|---|---|
| First message | Whole chat remounts on the id swap; glide cut; events can be lost | blocker |
| Before first token | No progress or stage for local servers | major |
| Thinking → tools | One step becoming a run swaps view branches: the fold pops, no animation | minor |
| Approvals | Banners pop in, no "waiting for approval" title, stale banner after Stop | major |
| Finish | Reload rebuilds the reply; opened sections snap shut | blocker |
| Suggestions and title | Suggestions pop in on a second reload; title appears only when a suggestions save follows | major |
| Stop | Races the save; reveal task not cancelled (INFERRED duplicate tail) | blocker |
| Errors | Live and reloaded errors look different; no-model notice not marked as an error | major |
| Motion | Unanimated: turn insert, fold swap, action bar, suggestions, banners, failure line, ring off | major |
