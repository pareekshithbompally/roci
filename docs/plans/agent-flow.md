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

## Phases

### 0. Eval baseline
A `roci eval` CLI command runs a question set against one data folder and a list of models. For each run it records:
the tool calls (names and arguments), repeats, whether the cap was hit, whether the answer ran out of steps, tokens,
time, and the answer. A rubric scores the answer. It prints one compact table per model and writes JSON for
comparing runs. This is a developer tool, not a test: it uses real models and keys (`docs/testing.md` keeps tests
off the network).

### 1. A real budget
- The hook owns `RunBudget { max, used }`. In `on_dispatch` it denies each call past the cap with
  `DispatchAction::Deny`, so the model sees a skipped result.
- Each model call carries one budget line ("4 of 10 tool calls left"), appended where the final note goes now, so the
  cached prompt prefix holds.
- The run ends with the existing final turn that has tools off.
- UX: a call counter in the tool strip; a capped reply ends with "Stopped at your N-call limit" and a **Continue**
  button that resumes with a fresh budget.

### 2. Repeats return the earlier result
A repeated call (same tool, same canonical arguments) gets the earlier result back with "You already called this;
use the result above". It costs no budget and doesn't turn tools off. A longer cycle (Gemini's 1–5 call pattern) gets
the nudge once.

### 3. Prompt
- Remove "One call at a time"; add the parallel line: run independent lookups together.
- Effort scaling: one meeting takes 1–3 calls; comparing or summarizing several takes 4–8; stop once you can answer.
- Start broad, then narrow.

### 4. Tools that need fewer calls
- `find` returns title, date and matching snippets, enough to answer without `read` in most cases.
- `response_format: concise | detailed` where a tool returns a lot.
- A broad search answers "N matches: narrow by date or person" instead of returning everything.
- `read` takes a range.

### 5. Light planning
An optional `plan(steps)` tool whose description says to skip it for single lookups, or one planning call with no
tools when the budget is above 4 (the facts needed and where to find them). The UI shows a plan card only when a plan
exists. The eval decides between the two, and whether planning is worth having at all.

### 6. Modes and model profiles
- Quick (today's flow, with phases 1–4) and Research (a larger budget, a plan, parallel lookups, an answer that cites
  each claim and names its gaps).
- Local models (llama, Apple on-device) get Quick only and a low budget.

### 7. Cache check
Check whether `active_tools` (deferred tools revealed by `tool_search`) removes definitions from the request and
breaks prompt caching. If it does, keep every tool sent and restrict the turn's tool choice instead.

## Open decisions (phase 0)
- **Corpus:** which meetings the eval asks about, and where they live.
- **Models:** which providers and models the baseline runs.
- **Scoring:** a keyword rubric, an LLM judge, or both.
