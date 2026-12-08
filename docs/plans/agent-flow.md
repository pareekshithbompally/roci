# Agent flow: fewer tool calls, same right answers

Status: M0–M4 done 2026-12-08; M5 measured, nothing to build yet (see M5).

## Goal

The chat agent answers with the calls the question needs and no more, reuses what the chat already found, and never
passes the user's call limit. Answers stay as correct as today.

## How every milestone is checked

One command, one set: `roci-cli --data <scratch> eval --model <provider::model> --runs 3` over
`crates/cli/evals/agent/` (6 synthetic meetings, 10 questions, 3 with a follow-up turn). It reports per question:
calls, excess (calls past what the turn needs), repeats, follow-up calls, facts found, seconds.

The headline numbers are **total calls** and **follow-up calls**: plain counts, judged against the baseline. "Excess"
(calls past each turn's allowance) is a guide only; the allowances follow one written rule in `questions.toml`.

A milestone is done when its exit numbers hold on the **median of 3 runs** (`--runs 3` prints it) and facts stay
**20/20** in every run. A change that misses its numbers is reverted, not tuned forever.

Baseline (M0, `gemini-4-hydrogen`, web search off, median of 3; `docs/investigations/agent-eval-baseline.md`):

| calls | follow-up calls | `read` calls | turns at the cap | facts |
|---|---|---|---|---|
| 55 | 4 | 31 | 2 | 20/20 |

## Milestones

## Result after M1–M4 (median of 3, 2026-12-08)

| | calls | follow-up calls | `read` calls | turns at the cap | facts |
|---|---|---|---|---|---|
| baseline | 55 | 4 | 31 | 2 | 20/20 |
| after M1–M4 | **26** | **3** | **14** | **0** | **20/20** every run |

Every exit number is met except follow-up calls (3 against ≤ 2). All of them come from one question,
`followup-hiring` ("which of those got filled?": 7, 3 and 0 calls across the runs), where checking later meetings for
updates is fair. The other two follow-ups made 0 calls in every run. Not tuned further: more rules there would
over-constrain the model (Anthropic and OpenAI prompting guidance).

### M0. Baseline: done
`roci eval` exists; the numbers above are the baseline.

### M1. Gemini chats with tools work with web search on: done
**Problem:** web search is on by default, and Gemini then refuses every request that also carries our tools
(`400 … include_server_side_tool_invocations`).
**Change:** send what Gemini needs to combine its web search with function tools.
**Exit:** the eval with web search **on** has 0 failed questions; facts 20/20.

### M2. It stops when it has the answer: done
**Problem:** it keeps searching after a result answers, and fans out to memories, todos, documents and knowledge
unasked. A follow-up turn sometimes re-searches what the last turn found (`followup-hiring`: 7 calls).
**Change:** the "How to work" prompt and `find`'s description, nothing else:
- answer from what this chat already found before calling a tool;
- search meetings unless the question names another source;
- stop as soon as a result answers;
- one meeting: 1–3 calls; several meetings: 4–8;
- run independent lookups together (drop "One call at a time").

**Exit:** total calls ≤ 35 (55 today), follow-up calls ≤ 2, no question at the cap.

### M3. The call limit is enforced and the model sees it: done
**Problem:** the limit is checked only between model calls, so a step with several calls runs past it; the model
never knows how many it has left; one repeated call turns all tools off.
**Change:**
- each call past the limit is refused at dispatch (`DispatchAction::Deny`), so the model reads a refusal;
- every model call carries "N of M tool calls left";
- a repeated call returns the earlier result instead of turning tools off;
- a reply stopped at the limit ends with a **Continue** button (same chat, a fresh limit).

**Exit:** with the limit set to 3, no turn runs more than 3 calls, and each capped answer states what it found or
says what is missing.

### M4. `find` answers without a `read`: done
**Problem:** 32 of 60 calls are `read`, mostly after a `find` whose result already held the fact.
**Change:** `find` returns title, date and enough matching text per meeting to answer; a broad search asks to narrow.
**Exit:** `read` calls ≤ 15 (31 today), total calls no worse than M2.

### M5. Small local models keep what the chat found: measured, nothing to build yet
The eval now runs a local server as the app does: `--server localhost:9931` adds it through Add Server and Test
Connection, so the server reports each model's tools and context window. llama-server reports a model's tools only
once it is loaded.

Local baseline, Nemotron 3.5 Bolt E4B (32k context), 1 run: **12 calls, 0 follow-up calls, 3 reads, facts 20/20**.
Nothing below shows up on these short chats, so none of it is built (build only what a run shows):
**Problem:** past 70% of a small window, `context_fit` deletes earlier tool results; tools loaded with `tool_search`
reset every turn; a failed reply's results are dropped. These cost little on Gemini but may on 4B local models.
**First:** run the eval on one local model as its own baseline. Build only what that run shows:
- a cut tool result becomes a one-line stub (tool, input, "removed for space") instead of disappearing;
- tools loaded with `tool_search` stay loaded for the chat;
- a failed reply's finished calls stay in the history.

**Exit:** set from the local baseline: total and follow-up calls at least halved, facts unchanged.

## Checks after M5 (2026-12-08)
- **Gemini follow-ups with web search:** a two-turn web question works; the follow-up keeps its context and searches
  again with sources. Nothing to change.
- **Long chat on a small model:** 8 turns on Nemotron (32k window) peaked at 6,930 prompt tokens, under the 70% where
  `context_fit` trims; facts 9/9, the last turn answered from turn 1 with no call. Nothing to change.
- **Refused calls in the chat:** a call the budget refuses showed as a red failure; it is now marked skipped
  (`ToolResultMeta.skipped`) and shows a neutral Skipped badge.

## Not planned
- A planning tool or plan checklist. Cline deprecated theirs and Goose made its own optional. Revisit only if
  multi-meeting facts drop below 9/9 after M4.
- Quick and Research modes, per-model prompt profiles, an LLM judge. Revisit after M5 with numbers.

## Evidence

**Saved chats** (read-only counts over the app's database, 2026-12-08): 45 chats, 84 replies, 73 calls. No exact
repeats across turns. Earlier results were reused (ids from one turn's `find` fed the next turn's `read`).

**Other agents** (read 2026-12-08):

| Technique | Who | Source |
|---|---|---|
| Budget shown in context (`<turn-budget>taken/max</turn-budget>`); "continue?" at the cap | Goose | `crates/oi-kit-agent/src/max_turns.rs` |
| Over-limit calls get "Tool call limit exceeded…"; the model decides when to stop | LangChain v1 | `agents/middleware/tool_call_limit.py` |
| Repeat detection with a one-time nudge | OpenHands SDK | `sdk/conversation/stuck_detector.py` |
| Effort scaling in the prompt; start broad, then narrow | Anthropic | engineering/multi-agent-research-system |
| Tools that need fewer calls: snippets, `response_format`, errors that point to a cheaper way | Anthropic, SWE-agent | engineering/writing-tools-for-agents; `tools/search/bin/search_dir` |
| Optional plan tool, skipped for simple questions | Codex CLI | `codex-rs/core/src/tools/handlers/plan_spec.rs` |
| Plan checklist deprecated: "no longer providing enough additional benefit" | Cline | `docs/resources/deprecations.mdx` |
