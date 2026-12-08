# Built-in tools: measure every source and tool

Status: baseline done 2026-12-08: every source and tool passes on three providers; nothing to fix from it. The eval
code waits to be committed (it needs two exports in `crates/api/src/lib.rs`, which holds another session's work in
progress). Follows `docs/plans/tools-review.md` (done).

## Baseline (1 run each, the 7 new questions)

| Model | Calls | Wasted | Facts and tool checks | Failed |
|---|---|---|---|---|
| Gemini 4 Hydrogen | 13 | 1 (one more lookup on the chart) | 10/10 | 0 |
| Claude Haiku 5.5 | 9 | 0 | 10/10 | 0 |
| GPT-6.2 Sol | 8 | 0 | 10/10 | 0 |

Every answer read by hand: all four open to-dos with owners; the status-update memory without a lookup (it is in the
prompt); "12 minutes" from the handbook; Priya as the launch owner with her meetings; Goa and Meera from the earlier
chat among ~270 others; `show` called with the right prices; `suggest_todo` proposed with its due date and the card to
confirm. Seeding (two memories, a Markdown document kept in Knowledge, one earlier chat) is idempotent.

## Why

The eval asks only about meetings, so it measures `find` and `read` on meetings and nothing else. To-dos, memories,
documents, knowledge (people, projects, topics), earlier chats, `show` and `suggest_todo` have no check, and Roci's own
MCP server hands `find`, `read` and `suggest_todo` to outside agents. Their reliability is unknown, not good or bad.
Measure first; change only what the numbers show (as in agent-flow and tools-review).

## What the eval gains

| Piece | How |
|---|---|
| Seed data | `crates/cli/evals/agent/`: `memories.toml` (a few memories, saved with `save_memory`), `documents/` (one Markdown handbook, kept in Knowledge as a `file` asset), `chats.toml` (one earlier chat, asked once through `stream_chat`). To-dos and knowledge come from the meetings' own summaries already (4 to-dos; 8 people, 2 organisations, 2 projects, 12 topics) |
| Seeding | Idempotent: what's already in the folder is left as it is; the eval waits until the document and the earlier chat are searchable, as it does for meetings |
| Tool checks | A turn may name tools it must call (`must_call`, e.g. `show` for a chart, `suggest_todo` for a new to-do); the row reports calls that matched |
| Questions | About 8 new ones, one per source or tool: open to-dos, a memory, the document, a person from knowledge, an earlier chat, a chart, proposing a to-do, a to-do done-or-open check |

## Then

1. Baseline: Gemini, Claude Haiku and GPT Sol, 1 run each on the new questions (a few cents).
2. Read every failure and every wasted call by tool; fix only what they show (descriptions, results, consistency).
3. A check that Roci's MCP server serves the same tools correctly to an outside agent.
4. One full run at the end on the three providers; nothing may get worse than the final numbers in
   `docs/investigations/agent-eval-baseline.md`.
