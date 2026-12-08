# Tranche 4 audit: no silent waits

Date: 2026-12-08. Read-only audit of f7122530 (Rust) and 479a7505 (Swift) against `docs/plans/chat-flow.md` Tranche 4
and the house rules. No code changed. Each finding was checked against the code at HEAD. The quote is the line it is
about.

## Verdict

The shape is right. There is one event path, the callbacks and the dead readers are gone, there is one progress type
per layer, and the speed is measured in Rust. `chat_wait.rs` is a well-bounded new module. No references to the removed
names are left outside history docs (the plan and old investigations).

Three things need fixing before this counts as done:

- **The committed tree doesn't build (#1).** `ChatView` reads `isPillUp`, which exists only in uncommitted voice work.
- **The silence limit can fail healthy replies.** It hears only the events the mapper sends, not every stream item, so
  long tool arguments or unstreamed thinking trip it (#2). Local models doing long prompt reading or waiting for the
  GPU are counted as "silent" too (#3, #4).
- **The preparing rows have three problems.** They are paired by tool name in Swift (#5), they ignore the setting that
  hides tool activity (#6), and their titles come from a fake call (#13).

## Findings

| # | Pillar | File:line | Finding | Suggested fix | Severity |
|---|---|---|---|---|---|
| 1 | 2 clean code | `app/Sources/Features/Chat/ChatView.swift:84` | `let voiceUp = voice?.isPillUp == true`. This voice-tranche edit was committed in 479a7505, but `isPillUp` is defined only in the uncommitted `VoiceViewModel.swift` (`git grep isPillUp HEAD` finds only this use). HEAD doesn't compile on its own. | Commit `isPillUp` with the voice work, or put `isActive` back at HEAD. Keep T4 commits to T4 files. | correctness |
| 2 | 7 correctness | `crates/api/src/chat.rs:1078`, `crates/api/src/chat_wait.rs:84` | `silence.hear(&event);` runs only for `AgentEvent`s. The mapper sends nothing for `StreamEvent::Arguments`, empty or opaque parts, encrypted reasoning, or text the citation filter holds back (`loop.rs:832` `_ => {}`). So a model writing a long tool argument, or thinking without streaming it (OpenAI and Gemini reasoning, high effort), fails with `provider_silent` while the stream is alive. The doc says "any sign of life restarts it", and the plan says "any item resets it". Neither holds. | Have the ai stream report liveness for every rig item, for example an `AgentEvent::Alive` the api drops after `hear`, or a `last_item: Instant` the mapper shares. A test: argument deltas for longer than `SILENCE_LIMIT` don't fail. | correctness |
| 3 | 7 correctness | `crates/api/src/chat.rs:1059`, `chat_wait.rs:119-121` | `let mut silence = SilenceLimit::new(SILENCE_LIMIT);` is armed the same way for local runtimes. llama-server's prompt reading can't be observed any more (`prompt_progress` is dropped by rig), and the in-process engine waits for its GPU turn (`run_in_gpu_turn`) without events. A long prompt on a slow Mac, or a reply queued behind dictation, gets "On-device didn't answer in 60 seconds". The server path's percent is always `Some`, so `self.loading = matches!(… percent: None …)` never pauses it. | Arm the limit only for cloud and remote providers (`LoadWatch::None` with a network provider). For local runtimes, either skip it or pause until the first item after the load. Decide this in `chat_wait`, not in `run_reply`. | correctness |
| 4 | 7 correctness | `crates/api/src/chat_wait.rs:71` | `Ok(_) \| Err(broadcast::error::RecvError::Lagged(_)) => continue,`. If the broadcast lags past the `ModelLoadChanged` for this model, `Settled` is never sent. `loading` then stays true, and the limit is paused for the rest of the reply, which brings back the silent spin T4 exists to remove. | On `Lagged`, send `Settled`. Resuming the limit is the safe default. | correctness |
| 5 | 1 split, 7 | `app/Sources/Features/Chat/LiveReply.swift:140` | `if let index = preparing.firstIndex(of: call.name) { preparing.remove(at: index) }`. Swift pairs "preparing" with "started" by tool name. rig says the Start name may change ("The call's end states the name it settled on", `rig-core event.rs:91`). A call that never runs (a malformed call, or the step guard ending the run) leaves its row spinning until the reply ends. Two calls of the same tool do pair, but only by luck of order. Pairing is a rule, and Rust has the rig `Part` and the call id. | Rust owns the pairing. `ToolCallPreparing` carries a key (the turn plus the part index), and `ToolCall` (or a new `ToolCallUnprepared`) names the key it settles, including on `End` with no run. Swift removes by key. | structural |
| 6 | 7 correctness | `app/Sources/Features/Chat/Components/ReplyView.swift:40-43` | `ForEach(Array((live?.preparing ?? []).enumerated()), id: \.offset) { … ActivityLabel(…) }` is drawn outside `segments(showingTools:)`, so preparing rows show even with "Show tool activity" off. They also sit below the whole reply rather than in the `ActivityRun`, as the plan's schematic has it, so the row jumps into a run (which may be collapsed) when the call starts. | Make preparing a step in `ReplySegments` (a `.preparing` step), so the hide rule and the run grouping both apply. | correctness |
| 7 | 7 correctness | `app/Sources/Features/Chat/LiveReply.swift:44-54`, `chat.rs:1062-1066` | `if let LoadSignal::Progress(progress) = signal { … send … }`. `Settled` is never forwarded, so after the load finishes, the header keeps "Loading the model…" (or a ring at 100%) through the prompt reading. Also, `default: progress = nil` clears the progress when the first event *arrives*, not when it shows, so the header flashes "Waiting for X · Ns" for a beat between "Loading" and the first words. | Send a load-done `ChatEvent` (or `Progress` with a done stage) when the load settles. In `LiveReply`, clear `progress` when the first part is revealed, not when it is received. | correctness |
| 8 | 1 split | `crates/ai/src/lib.rs:49-51` | `#[error("{provider} didn't answer in {seconds} seconds. Try again, or choose another model.")]`. This puts UI wording in Rust, unlike every other variant (`"network: {0}"` and so on). "Try again" duplicates `Recovery::Retry` (`lib.rs:86`), which the UI offers anyway. The T5 plan says "Swift words them". | Make the Display terse (`"provider silent for {seconds}s"`), and let Swift word `provider_silent` from the code plus `provider` and `seconds`. If T5 adds the reason fields, carry them there. | structural |
| 9 | 2 dead code | `app/Sources/Client/Models/AppEvent.swift:30-31`, `Client/Local/AppEvent+Bindings.swift:35-36`, `crates/ffi/src/types/chat.rs:375-382` | `case modelLoadStarted(modelId: String)` and `case modelLoadChanged(…)` have no Swift reader left now that chat dropped `loadingModel`. The FFI variants and the Swift mirror cross for nothing. | Drop them from the FFI `ApiEvent` and from `AppEvent`, keeping only the core event `chat_wait` reads. Or name the consumer that is coming. | structural |
| 10 | 7 correctness | `crates/ai/src/agent/loop.rs:764-768, 898` | `tokens_per_second: self.clock.tokens_per_second(self.usage.output_tokens)`. `output_tokens` includes reasoning tokens that were never streamed (OpenAI and Gemini hidden thinking), but the clock starts at the turn's first streamed item, so a thinking model's speed comes out inflated, sometimes several times over. | Divide `output_tokens - reasoning_tokens` when reasoning wasn't streamed (no `ReasoningDelta` was seen), or start the clock at the request. Say which in the doc comment. | correctness |
| 11 | 7 correctness | `crates/api/src/chat.rs:1057` | `let _following = load.follow(&backend.inner.events, load_signals);` lives until `run_reply` returns, through the save, the notice and the title and follow-ups call. The llama-server SSE stays open and keeps sending into `load_heard`, which nothing reads any more. | `drop(_following)` next to `drop(events)` (line 1123). | correctness |
| 12 | 4 reuse | `app/Sources/Features/Chat/ReplyWords.swift:21` | `return seconds < 1 ? waiting : waiting + MenuOption.factSeparator + "\(seconds)s"` is a fourth hand-rolled duration format. It isn't localised, and it can't show minutes. `AnalyticsWords.duration` already uses `Duration.formatted(.units(… width: .narrow))`. | `Duration.seconds(seconds).formatted(.units(allowed: [.minutes, .seconds], width: .narrow))`. Move it into the shared helper, and fold `ToolCallTitle.duration` into the same helper. | structural |
| 13 | 4 patterns | `app/Sources/Features/Chat/Components/ToolCallTitle.swift:45-48` | `let call = ToolCall(id: "", name: name, inputJson: "{}", state: .running)` builds a fake call to borrow the title. With no arguments, `read` resolves to `read.meeting`, so it says "Retrieving meeting…" even when reading a document. `find`, `show` and `suggest_*` fall through to "Running find…" and similar. | Give preparing titles their own tool-level label (the verb without the mode), or wait for T6, where Rust sends titles. Don't fake a call. | structural |
| 14 | 6 organization | `crates/api/src/chat.rs:821-830, 1055-1078` | The `LoadWatch` choice (`let load = match &runtimes.on_device { … }`) and the select arms (forward progress, build `Error::Silent`) are inline in `chat.rs` (1454 lines). `ChatModel` and `Reply` each gained `provider_title` and `load`, copied field by field. | Move `LoadWatch::for_runtime(&runtimes, &model_id)` into `chat_wait`, plus one `ReplyWait` there (follower, receiver and limit) with `next() -> WaitSignal` and `into_error()`. `run_reply` then has one arm for it. | structural |
| 15 | 2 clean code | `crates/api/src/chat_wait.rs:44` | `Following::Server(follower) => follower.stop(),` is redundant: `ModelLoadFollower` already aborts in its own `Drop`. | Drop the arm's call, or make `Following` hold an abort-on-drop handle for both. | nit |
| 16 | 2 docs | `docs/architecture.md:75` | It still lists `ToolCallStarted`, `ToolCallFinished`, `SourcesFound`, then `Finished` or `Failed`. It is missing `ToolCall`, `Progress`, `ToolCallPreparing`, `Stopped`, `Suggestions` and the silence limit. | Update the "A chat turn" paragraph. | nit |
| 17 | 2 naming | `crates/ai/src/providers.rs` (`StreamProgress`, `ProgressStage::Loading*`), `crates/api/src/chat.rs` (`ChatEvent::Progress`), FFI and Swift mirrors | These now mean only "a local model's load", but they are named after the stream. Inside a type that is only a load, `Loading*` is redundant. | Rename to `ModelLoad` / `LoadStage { Weights, Draft, Projector }` / `ChatEvent::ModelLoad` across the layers in one pass. | nit |
| 18 | testing | `app/Tests/FeaturesTests/ChatViewModelTests.swift:94-96` | `turn.apply(ChatMessage(… tokensPerSecond: 45)); #expect(turn.tokensPerSecond == 45)` tests a plain mapping, which `docs/testing.md` says not to test. | Delete those three lines. | nit |

## Checked and fine

- `tokio::select!` with `silence.expired()` (an `&self` borrow) builds the future again on each loop with the current
  pause state, and the other arms are cancel-safe (`Stream::next`, `mpsc::recv`, `cancelled`). A `None` from
  `load_heard.recv()` only turns that arm off for one pass.
- The silence limit pauses while a tool runs (counted, `saturating_sub`), which covers MCP approval waits.
- FFI mirrors (`StreamProgress`, `ProgressStage`, `ChatEvent::{Progress, ToolCallPreparing}`,
  `ChatMessageView.tokens_per_second`) are `From`-only and sit beside their neighbours in `types/chat.rs` and
  `types/reply.rs`.
- Swift reuses `ProgressRing`, `ActivityLabel`, `StatusBadge`, `Motion.clockTick` (one token now shared with the
  dictation) and `MenuOption.factSeparator`. `ReplyWords` follows the `AnalyticsWords` pattern.
- The Rust tests match the plan's minimal set: Start becomes `ToolCallPreparing` (inside the existing end-to-end test),
  and the silence limit with tools and the engine load runs on paused tokio time.

## Resolution (2026-12-08)

| # | Outcome |
|---|---|
| 1 | Fixed (ef39c53b): the committed chat view uses `isActive`. The CLI's committed event match also missed the T4 events and is fixed in the same pass. |
| 2 | Fixed: the agent stream sends `Working` for anything the model sends that shows nothing, which keeps the silence limit from running out. |
| 3 | Fixed: the limit holds only for a provider that isn't on this device (`ReplyWait`, armed when there is no local load). |
| 4 | Gone with #3: no limit is paused on a load any more. A lagged engine event only leaves the status a step behind until the first words. |
| 5 | Fixed: Rust keys each call being written (`turn.part`) and sends `ToolCallPrepared` with that key. Swift never pairs by name. |
| 6 | Fixed: a call being written is a `.preparing` step in the reply's step list, so the activity run and "Show tool activity" apply. |
| 7 | Fixed: the load reports `Loaded` ("Reading the prompt…"). The status clears when the first part shows, not when an event arrives. |
| 8 | Shortened to "Gemini didn't answer in 60 seconds" (the retry is the recovery's job). Swift wording by code comes with T5's error step. |
| 9 | Kept on purpose: the two load events are part of the app event contract (core → FFI → Swift like every event). Removing them would need a new filter in the event stream. |
| 10 | Fixed: thinking the model kept to itself is left out of the tokens, as it was out of the time. |
| 11 | Fixed: the waits are dropped with the stream, before the save and the extras. |
| 12 | Fixed: the wait counter uses `Duration.formatted(.units(...))`, as Analytics does. |
| 13 | Fixed: tool-level preparing labels (`ToolCallTitle.preparing`); MCP tools show `server · tool…`. |
| 14 | Fixed: `ReplyWait` and `LoadWatch::of` in `chat_wait.rs`; the reply loop has one arm for the waits. |
| 15 | Fixed: only the engine's task is aborted by hand; llama-server's follower stops itself. |
| 16 | Fixed: architecture.md's chat-turn paragraph. |
| 17 | Fixed: `ModelLoad` / `LoadStage` / `ChatEvent::ModelLoad` in every layer. |
| 18 | Fixed: the test checks behaviour only. |
