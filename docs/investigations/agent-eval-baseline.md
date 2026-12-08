# Agent eval baseline (2026-12-08)

## Final, all fixes in (2026-12-08)

| Model | Runs | Calls | Follow-up calls | Reads | Facts | Failed |
|---|---|---|---|---|---|---|
| Gemini 4 Hydrogen | median of 3 | **25** (55 at the start) | **0** | 14 | 20/20 every run | 0 |
| Claude Haiku 5.5 | 1 | 14 | 1 | 1 | 20/20 | 0 |
| GPT-6.2 Sol | 1 | 11 | 1 | 0 | 20/20 | 0 |

## Other models (2026-12-08, after the tools review)

Same set, 1 run each, from the build with the steady tool list: **Claude Haiku 5.5: 14 calls, 1 follow-up call, facts
20/20**; **GPT-6.2 Sol: 12 calls, 1 follow-up call, facts 20/20**; no failures. Gemini 4 Hydrogen's median is 26.

## After M1–M4 (2026-12-08)

Same command, same set. Median of 3: **26 calls** (55), **3 follow-up calls** (4), **14 reads** (31), no turn at the
cap (2), facts 20/20 in every run.

| run | calls | follow-up calls | `read` calls | facts |
|---|---|---|---|---|
| 1 | 34 | 7 | 18 | 20/20 |
| 2 | 26 | 3 | 14 | 20/20 |
| 3 | 22 | 0 | 11 | 20/20 |

What moved it: `find` returning the passages that hold the facts (M4) removed most `read`s; the prompt (M2) stopped
the fan-out into memories, todos, documents and knowledge, and the double-check listing; the enforced limit (M3)
removed the turns at the cap. The follow-up calls left are one question (`followup-hiring`) checking later meetings
for updates.

## Baseline of record: median of 3 runs

`roci-cli --data <scratch> eval --model gemini::gemini-4-hydrogen --runs 3`, web search off. Milestones in
`docs/plans/agent-flow.md` are judged against this row.

| run | calls | follow-up calls | `read` calls | excess | repeats | turns at the 10-call cap | facts |
|---|---|---|---|---|---|---|---|
| 1 | 53 | 6 | 31 | 31 | 0 | 2 | 20/20 |
| 2 | 55 | 4 | 31 | 33 | 0 | 1 | 20/20 |
| 3 | 61 | 3 | 32 | 40 | 0 | 3 | 20/20 |
| **median** | **55** | **4** | **31** | **33** | **0** | **2** | **20/20** |

Excess uses the allowance rule written in `crates/cli/evals/agent/questions.toml`. The single first run below used
earlier, looser allowances; its call counts stand, its excess figure doesn't compare.

## First run (1 run, for the record)

Phase 0 of `docs/plans/agent-flow.md`. `roci eval` on the synthetic set (`crates/cli/evals/agent/`: 6 meetings, 10
questions, 3 of them with a follow-up turn), model `gemini::gemini-4-hydrogen`, web search off, 1 run.

### Result

| question | kind | calls | excess | follow-up calls | facts | secs |
|---|---|---|---|---|---|---|
| none-decline | none | 0 | 0 | – | 0/0 | 2.0 |
| single-pro-price | single | 5 | 3 | – | 1/1 | 11.8 |
| single-ivo-start | single | 4 | 2 | – | 1/1 | 18.9 |
| single-ce-owner | single | 8 | 6 | – | 1/1 | 23.3 |
| multi-launch-date | multi | 8 | 3 | – | 3/3 | 15.4 |
| multi-blockers | multi | 10 | 4 | – | 3/3 | 30.4 |
| multi-brightline | multi | 10 | 5 | – | 3/3 | 32.6 |
| followup-pricing | single | 3 | 1 | 0 | 3/3 | 12.4 |
| followup-hiring | single | 9 | 7 | 7 | 3/3 | 25.7 |
| followup-firmware | multi | 3 | 0 | 1 | 2/2 | 19.7 |
| **total** | | **60** | **31** | **8** | **20/20** | |

Calls: 28 `find` (15 meetings, 5 memories, 3 todos, 3 documents, 2 knowledge) and 32 `read`.

### What it shows

1. **Answers are right; calls are about twice what is needed.** 31 of 60 calls were past what a good answer takes.
   Two multi-meeting questions ran into the 10-call cap.
2. **The model keeps going after it has the answer.** `single-ce-owner`: the first `find` had the fact; then it
   listed meetings, read another one, and searched knowledge, todos and memories before answering.
3. **Follow-ups can ignore the turn before.** `followup-hiring`, turn 2 ("which of those got filled?"): turn 1 had
   already said Ivo filled a firmware role. Turn 2 made 7 calls (other meetings, memories, documents, knowledge, and
   the same meeting again as a transcript). The other two follow-ups did reuse (0 and 1 calls), so this varies.
4. **Exact repeats aren't the problem (0).** The waste is wide, "to be thorough" searches across every scope, and
   `read` after a `find` whose snippet already answered.

### Bug found on the way

Gemini with web search on and our tools fails every turn: `400 Please enable
tool_config.include_server_side_tool_invocations to use Built-in tools with Function calling.` Web search is on by
default, so default Gemini chats with tools fail. Not fixed here; the eval turns web search off.

## Next

Rerun the same command after each change; compare calls, excess, follow-up calls and facts.
