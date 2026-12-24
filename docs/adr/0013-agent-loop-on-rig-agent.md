# 0013. The agent loop runs on rig-agent, with our rules as a hook

Status: accepted, 2026-12-02

## Context
The TS agent was one `streamText` call with a 10-tool-call limit and two per-step rules: step_guard (at the limit, or on a repeated call, the next step has tools off and an "answer now" message) and context_fit (history trimmed to 70% of the context window before each step). In Rig 0.47.1 the agent runtime is a separate crate, `rig-agent` 0.47.1 (`rig-core` holds the models). Its runner calls `AgentHook::on_completion_call` before every model call; the hook may return a `RequestPatch` for that turn only, with `tool_choice`, `active_tools`, `history` (replacing the turn's history) and `preamble`. `default_max_turns` caps the turns; `stream_prompt` streams text, reasoning and tool-call deltas.

## Decision
- `ai::agent::loop` uses rig-agent's runner and streaming, pinned `=0.47.1` like rig-core. We don't write our own step loop.
- step_guard and context_fit are one `AgentHook`. At each `on_completion_call` it counts the tool calls so far and checks for a repeat; on a hit it returns `tool_choice: None` and the history with the "answer now" message appended. Otherwise it returns the history trimmed by context_fit.
- The turn cap is `default_max_turns` = the tool-call limit + 1, as before.
- `on_tool_call` is the hook's dispatch event (`on_dispatch`); citations and extras run after the run settles.

## Consequences
rig-agent joins rig-core and rig-rmcp as a pinned dependency of crates/ai. If a later Rig removes these hooks, this ADR is replaced by our own loop.

## Amendment, 2026-12-08: the tool-call budget
- The limit is enforced per call in `on_dispatch`, not between model calls: each tool call runs, or is refused with
  `DispatchAction::Deny` as a repeat (same tool, same input, already run this turn; not counted) or as past the limit.
  The model reads the refusal as the call's result, so calls made at once in one step can't pass the limit.
- A repeated call no longer turns tools off; it is refused and the model is pointed to the earlier result.
- Each model call carries "Tool calls used: N of M" as its last message once a call has run.
- Once the limit is spent, the next model call has tools off and the "answer now" note, as before. For a request that
  sets its own `toolConfig` (Gemini with web search), tools go off inside that config: Rig refuses a tool choice beside it.
- The turn cap is `max_tool_calls * 2 + 1`, room for one refused call per run call.

## Amendment, 2026-12-08: the budget note rides in the tool result; a reply's history is append-only
- A thinking model's blocks are bound to everything before them: system, tools and earlier messages (Anthropic,
  "prefix checks": "Changing, inserting, moving, or deleting an earlier message counts"). The "Tool calls used: N of
  M" note was added at dispatch, so it was never in Rig's history and the next call's prefix lost it: Claude Haiku 5.5
  rejected the request with a 400 after a reply's second tool step.
- The note now joins the result of each call that ran (`on_outcome`, `OutcomeAction::Replace`), where Rig keeps it.
  Within a reply each request's history is the one before plus what came since (tested). Only the final "answer now"
  note is still added at dispatch: nothing follows it in the reply.
- Rig 0.47.1 protects models its catalog marks `binds_context` (it asks Anthropic to `drop_block` mismatched blocks):
  Opus 5 and 5.5, Sonnet 5.5, Fable. Its catalog doesn't mark Haiku 5.5, so for Haiku nothing may edit a reply's
  history. Still editing it, and open: a connected app's tool revealed mid-reply changes the tool list; `context_fit`
  trims history past 70% of the window.
- Trimming (context_fit) no longer moves on every call: past `PRUNE_ABOVE` (70%) of the window it cuts the earlier
  turns down to `PRUNE_TO` (50%) and the reply keeps that cut (`RunState.kept_from`) while it still fits, so each call's
  history extends the one before; it cuts again only past 70%. Closes the trimming case above. Still open: a
  connected app's tool revealed mid-reply on a model Rig doesn't mark as binding (Haiku 5.5). Setting `block_binding`
  through `additional_params` was probed and rejected: it replaces Rig's own `thinking` object (Sonnet 5.5 lost its
  `type: adaptive`). Clean routes: a Rig release whose catalog marks Haiku 5.5, or `Messages::with_facts` with a
  `Compat { binds_context: true, .. }` override.

## Amendment, 2026-12-09: left as they are

- The in-process llama.cpp engine runs with thinking off; llama-server models keep their own thinking switch.
- OpenAI citation cleaning stays in the loop's `CitationFilter`. Moving it into the provider adapter changes nothing the
  user sees, so it is not done.

## Amendment, 2026-12-22: Rig 0.47.2
The four Rig crates are pinned `=0.47.2`, a patch with no API change for us. 0.48 is a release candidate and waits until it is final.

## Amendment, 2026-12-24: trimming suits a small window, and earlier thinking isn't sent
- The messages' share (70%) is taken of the window left after the instructions and tools, not of the whole window: with
  a 16K on-device model those take over half of it, and the old rule left the messages almost nothing.
- An estimate never refuses. A turn too big for its share goes alone, without the earlier turns; the provider says
  whether it fits, and Rig's own check (`ErrorReport::is_context_overflow`) turns its refusal into `ContextTooLong`.
- Earlier replies' thinking is kept for the user and not sent. We save it without its model or signature, so Rig sent
  it as plain answer text. Thinking inside the reply being written is Rig's, and is sent back as before.

## Amendment, 2026-12-24: a paused reply goes on, and every finished call is counted
- Claude pauses a long web search (`stop_reason: pause_turn`); Rig ends the run there. `RunStream` starts another run
  whose prompt is the paused reply, unchanged, at most `MAX_RESUMES` times. The tool-call budget is the reply's, not the run's.
- `AgentEvent::CallFinished` carries the tokens used so far, so a reply that fails or is stopped logs the calls it
  finished. The call cut off partway isn't counted: Rig gives no usage for it.
- Claude keeps `web_search_20250305`: Anthropic's basic search, on every model. The later versions filter results with
  code execution, which older models refuse and zero data retention excludes by default. OpenAI's is `web_search`.

## Amendment, 2026-12-24: on-device models aren't asked for a title and follow-ups
- Gemma 4 E2B leaked the block in 7 of 9 first replies, most often writing the title and bullets in place of the answer.
  Nothing taken out afterwards can bring that answer back, so `read_chat_ending` doesn't ask an on-device model for it.
- Those chats are named by their first message and get no follow-ups. A second, smaller call for them would keep the
  model busy after every reply, so there isn't one.
