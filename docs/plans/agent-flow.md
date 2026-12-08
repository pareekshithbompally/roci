# Agent flow: budget, planning, research

Status: proposed, 2026-12-08. Measure first (phase 0), then change the loop in the order below; the eval decides
what stays.

## Why

Models burn through their tool calls, don't plan, and rush the answer. The loop (`crates/ai/src/agent/loop.rs`, on
rig-agent per ADR 0013) has one phase: call tools until the model stops. Our only controls are a cap the model can't
see and an "answer now" note. Today:

- **The cap can be passed.** `step_guard` checks between model calls, so every parallel call in one step runs.
- **The model never sees its budget.**
- **One repeated call turns tools off for the rest of the run**, which forces the rushed answer.
- **The prompt says "One call at a time"**, so independent lookups run one after another and use up turns.
- **Nothing asks for a plan or checks coverage before answering.**

## What other agents do (read 2026-12-08)

| Technique | Who | Source |
|---|---|---|
| Budget shown in context (`<turn-budget>taken/max</turn-budget>`); "continue?" at the cap | Goose | `crates/oi-kit-agent/src/max_turns.rs` |
| Re-plan with "you have {remaining_steps} steps remaining"; one call with no tools when steps run out | smolagents | `src/smolagents/agents.py`, `prompts/toolcalling_agent.yaml` |
| Over-limit calls get "Tool call limit exceeded…"; the model decides when to stop | LangChain v1 | `agents/middleware/tool_call_limit.py` |
| Repeat detection plus a one-time nudge ("Repeating the exact same call again will not work") | OpenHands SDK | `sdk/conversation/stuck_detector.py` |
| Hash of tool name and arguments, cycles of 1–5 calls; an LLM judge that tells loops from batches | Gemini CLI | `services/loopDetectionService.ts` |
| Optional `update_plan`; "do not use plans for simple or single-step queries" | Codex CLI | `codex-rs/core/src/tools/handlers/plan_spec.rs` |
| Plan checklist **deprecated**: "no longer providing enough additional benefit" | Cline | `docs/resources/deprecations.mdx` |
| Effort scaling in the prompt (simple: 3–10 calls); start broad, then narrow | Anthropic | engineering/multi-agent-research-system |
| Tools that need fewer calls: snippets, `response_format`, errors that point to a cheaper way | Anthropic, SWE-agent | engineering/writing-tools-for-agents; `tools/search/bin/search_dir` |
| Hide tools by masking, not removing, so the KV cache holds | Manus | blog: Context Engineering for AI Agents |

What this tells us: enforce the budget hard and show it to the model; keep planning light and optional (heavy
checklists were dropped by the projects that tried them); the largest saving is in tool design.

## What the saved chats show (2026-12-08)

Read-only counts over the app's own database: 45 chats, 84 replies, 73 tool calls.

- No exact repeat calls across turns, and no meeting, chat or document fetched again in a later turn. The model does
  use earlier results: ids from one turn's `find` feed the next turn's `read`.
- What feels like burnt calls is a widened search done one call at a time (7 `read`s in a row for one chart).
- Three places where our code makes the model lose or redo work:
  1. Tools loaded through `tool_search` reset every turn (`DeferredTools` is new per run), so the model has to search
     for them again.
  2. Past 70% of the window, `context_fit` deletes every earlier tool result outside the last 3 messages. On the
     small local models (about half the replies) the model then has nothing to reuse.
  3. A failed reply is left out of the history whole, tool results included.

## Phases

Each phase is measured against phase 0; it stays only if it cuts calls or raises coverage without hurting the other.

### 0. Eval baseline
`roci eval` on a scratch data folder: synthetic meetings (`crates/cli/evals/agent/`), questions of three kinds (no
tools needed, one lookup, several meetings) and follow-up turns that should reuse the first turn's results. Per
question it records calls, repeats, calls in follow-up turns, whether the cap was hit, time, tokens, and must-mention
coverage (keyword match). No LLM judge yet.

### 1. Keep what the chat already has
- Tools revealed by `tool_search` stay loaded for the whole chat (rebuilt from `revealed_tools` in the stored results).
- When `context_fit` must cut, an old tool result becomes a one-line stub (tool, input, "removed for space") instead
  of disappearing, so the model knows what it already looked up.
- A failed reply's finished tool calls stay in the history.

### 2. A real budget
- `on_dispatch` denies each call past the cap (`DispatchAction::Deny`), so parallel calls can't overshoot it.
- Every model call carries "N of M tool calls left".
- A repeated call returns the earlier result with a note instead of turning tools off.
- A capped reply ends with **Continue** (fresh budget, same chat).

### 3. Prompt
Remove "One call at a time"; run independent lookups together. Effort scaling: one meeting 1–3 calls, several 4–8;
stop once you can answer.

### 4. Tools that need fewer calls
`find` returns enough (title, date, snippets) to answer without `read` in most cases; broad searches ask to narrow;
`read` takes a range.

### 5. Light planning, only if phase 0–4 numbers still show rushed multi-meeting answers
An optional `plan(steps)` tool, skipped for single lookups.
