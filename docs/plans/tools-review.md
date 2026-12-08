# Built-in tools: reliability review

Status: done 2026-12-08 (R1, F1, T1, C1, F2, F3; history kept append-only). Open: an app tool revealed mid-reply on
Claude Haiku 5.5 (ADR 0013). Follows `docs/plans/agent-flow.md` (M0–M5 done).

## Scope

The three tools the model actually uses (the app's own chats, read-only counts, 2026-12-08): `find` 38 calls, `read`
23, `tool_search` 7; every other built-in tool 1 call or none. Only structural changes that make tool calling more
reliable, each backed by a failure seen in the chats or the eval and by the guidance below. No cosmetic changes.

## Guidance it is checked against (read 2026-12-08)

| Point | Source |
|---|---|
| "If you choose to truncate responses, be sure to steer agents with helpful instructions" | Anthropic, Writing effective tools for agents |
| Tools should offer "pagination, range selection, filtering, and/or truncation with sensible default parameter values" | same |
| A search tool should return "only relevant log lines and some surrounding context" | same |
| "Provide extremely detailed descriptions. This is by far the most important factor in tool performance" | Claude docs, Define tools |
| Tool definitions stay cached across turns; changing `tool_choice` invalidates the cache | same |

## Changes

### R1. A transcript read shows enough, and says how to get the rest
**Failure:** `read` cuts any transcript to 4,000 characters (its first 60% and last 40%; a one-hour meeting is about
60,000), with a bare `[…]` where the middle was. The model can't answer "what exactly did X say" and isn't told how
to find the part it didn't see. The same 4,000 cap is defined a second time in `prompts/meetings.rs` for @-mentioned
meetings.
**Change:** one transcript cap, raised to fit current context windows (about 24,000 characters), used by both. Where a
transcript is cut, the marker says what was left out and how to get it: `find` in meetings with this meeting's id and
a query.
**Check:** a tool test (the cut, its note and the meeting id). An eval question can't tell this apart: since M4 a
fact in the middle of a transcript is reached by `find`'s passages anyway.
**Done:** one cap (`tools::MAX_TRANSCRIPT_FOR_LLM`, 24,000) and one cut (`structured::excerpt_transcript`) for `read`
and attached meetings; `read`'s own copy of the cut is gone.

### F1. A meeting search honours its dates
**Failure:** `from_date` and `to_date` apply only to listing meetings without a query. "What did we decide about
pricing last week?" sends a query and dates; the dates are silently dropped and results come from any time.
**Change:** a meeting search keeps only meetings inside the dates, and its result says the range it searched.
**Check:** a tool test: a dated search returns only the meetings inside its dates, and says the range. (Whether the
model sends dates is its own choice; the eval's keyword check can't score "only these meetings".)
**Done:** a dated search lists the range's meetings and searches within them (`Indexer::search_meetings` takes a list
of meetings now), so meetings outside the range can't crowd out those inside it.

### T1. Tools found once stay loaded for the chat
**Failure:** tools found with `tool_search` (charts, to-do changes, memory, connected apps) are forgotten at the next
reply: the model searches again, or calls the tool it saw in the history and is refused. Seen in the app's chats as
`tool_search` in back-to-back turns.
**Change:** a reply starts with the tools the chat's earlier `tool_search` results revealed (already stored with each
result as `revealed_tools`).
**Check:** a new two-turn eval question that draws a chart, then changes it. The second turn makes no `tool_search`.

**Done, together with C1 below.**

### C1. Built-in tools are always sent; only connected apps' tools are found with `tool_search`
**Failure:** `active_tools` removes hidden tools' definitions, so revealing one changes the tool list, which is the
start of every request: the provider's whole prompt cache misses (Anthropic: tools → system → messages; "Modifying
tool definitions … invalidates the entire cache"). Hiding `show`, `suggest_todo`, `suggest_memory` and
`generate_image` also cost a `tool_search` every reply (7 searches against 1 `show` call in the app's chats).
**Change:** the built-ins are always sent (as OpenCode sends its whole tool list); only MCP app tools stay deferred,
and with T1 the list only grows within a chat. ADR 0014 amended.
**Check (3-turn chat drawing tables and a chart, Gemini, 2 runs each):** cache hit rate 49%, 49% → **62%, 55%**;
`tool_search` 3, 3 → **0, 0**; input tokens 101k, 104k → **81k, 71k**; tool calls 20, 21 → **16, 13**.
Full set, median of 3: calls 26 (26), follow-up calls 2 (3), reads 14 (14), facts 20/20 every run: no regression.

**Checked on three providers (3-turn chat with tables and a chart, 2 runs each, before → after):**

| Model | Cache hits | `tool_search` | Input tokens |
|---|---|---|---|
| Claude Haiku 5.5 | 44%, 45% → 73%, 85% (after the fix below) | 1, 1 → 0, 0 | — |
| GPT-6.2 Sol | 23%, 20% → 58%, 67% | 1, 1 → 0, 0 | 20.5k, 27.0k → 20.9k, 16.2k |
| Gemini 4 Hydrogen | 40%, 45% → 51%, 55% | 3, 3 → 0, 0 | 89k, 91k → 72k, 73k |

**Found on the way: Claude rejected replies with two or more tool steps** (400, a thinking block "bound to a
different conversation"): the budget note was added per request and dropped from the next, editing the history a
thinking model's blocks are bound to. Fixed by carrying the note in the tool result (ADR 0013 amendment). A forced
multi-step question on Haiku: before, both turns failed; after, 5 steps and 4 calls, facts 3/3.

### F2. Searching to-dos and memories doesn't need every word to match
**Failure:** to-do and memory search keeps an entry only when it contains every word of the query. Models write
several-word queries; one extra word returns nothing and the model retries elsewhere (seen in the eval:
`find in memories "hiring firmware support lead filled"` → nothing).
**Change:** rank entries by how many query words they contain; show those with at least one.
**Check:** a tool test: a several-word query finds the entry that holds most of its words.
**Done:** `rank_by_words` keeps entries with at least one of the query's words, most matches first; words under 3
letters count only in a query of nothing longer.

### F3. Searching inside one meeting returns focused passages
**Failure:** a search inside one meeting prints each matching chunk whole (up to 2,000 characters, five of them),
unlike the cross-meeting search, which since M4 shows the part around the match.
**Change:** the same passage rule as the cross-meeting search.
**Check:** a tool test: passages are cut around the query's words.
**Done:** `search_within_meeting` uses `take_passage` like the cross-meeting search; it is the search R1's cut note
points to.

## Not planned
- Reading several meetings in one call: the guidance doesn't cover batching, parallel calls already work, and reads
  fell from 31 to 14 after M4.
- Ignoring short words in `tool_search`, one `id` parameter for `read`, uniform id labels, warnings for parameters a
  scope ignores, shorter `tool_search` results: no failure seen.
- Longer descriptions for every tool: revisit only if a check above fails on the model misusing a tool.

## How it's measured
Each change: a cheap check with `roci-cli eval --only` on its new question (1 run), or its tool test. At the end, one
full `--runs 3` on Gemini against the agent-flow result (26 calls, facts 20/20 in every run), plus one run on the local
Nemotron. Nothing may get worse.
