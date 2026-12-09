# Plan: retrieval quality: structure cuts, contextual passages, a reranker, proved by numbers first

Status: approved 2026-12-09. Phase 0 (the retrieval eval and today's baseline) comes first; no search code changes
until its numbers exist.

## Why
Document search is the agent's main cost lever: one `find` over documents returns up to 5 passages of up to 2,000
characters (about 2,500 tokens). Better ranking lets it return fewer, better passages: higher accuracy, lower cost.

## Candidates, cheapest first
| # | Change | Runtime cost |
|---|---|---|
| S | **Structure cuts**: passages break at Markdown headings, list items and table rows; sentence cuts only inside a long section | Free |
| C | **Contextual passages**: each passage indexed with a header, "Document › Section › Subsection". 2a from the document's own title and headings; 2b a one-line summary written per passage by the on-device model | 2a free; 2b one on-device call per passage at index time |
| R | **Reranker**: an on-device cross-encoder (Qwen3-Reranker 0.6B, through the bundled llama.cpp) re-scores the top ~30 hits; the agent gets the best 3 | $0, some latency per search |

## Phase 0: the retrieval eval (no model calls, $0, repeatable)
- `roci-cli retrieval --data <scratch> [--suite crates/cli/evals/retrieval]`: seeds the suite's documents into a scratch
  data folder, waits until every one is indexed, asks each query through the same `search_documents` the `find` tool
  uses (top 10), and writes a JSON report beside the data.
- Corpus: `crates/cli/evals/retrieval/`: 30 synthetic Markdown documents with real structure, 150 labelled queries.
  Labels are tuples **(query, kind, document, verbatim answer span)**. Spans, not passage ids, so every variant's
  cutting is judged the same way. Spans are 20–160 characters, so the 200-character overlap always holds one whole.
- Kinds: exact (25), paraphrase (30), section (20), pronoun (20), table (20), multi (15, two documents), absent (20).
- Metrics, overall and per kind: Recall@1/3/5/10 (answer spans found), MRR@10, nDCG@10, tokens at k (what the agent
  would read), tokens to the first hit, search latency p50/p95; absent queries: the share that return any passage.
- Limits: the CLI has no Mac document reader, so PDF, scanned and Word extraction are out of this eval; it measures
  ranking over text, which is what S, C and R change.

## Phase 0 result (docs/investigations/retrieval-baseline.md)
Recall@5 0.52, and three defects in the shared hybrid search: the keyword leg needs every word (3 of 130 queries match;
with OR, keyword-only Recall@5 is 0.90), one passage per document, and a hard vector floor.

## Phase 0.5: fix the three defects, re-measure
Keyword leg ORs its terms (BM25 ranks them); documents return passages (a few per document), not one; the floor is
re-tuned on the eval, with absent queries as its check. Add a keyword-style form of each query.

## Phase 1–3: each variant, run against the same queries on its own fresh data folder
Gates, set before any work:
| Variant | Kept only if |
|---|---|
| S | Recall@5 +3 points overall, no kind worse |
| C 2a | Recall@5 +5 points on section and pronoun queries, no overall drop |
| C 2b | Beats 2a by 3 points, else dropped |
| R | Recall@3 with R ≥ the baseline's Recall@8, p95 latency added ≤ 300 ms |

Comparisons are paired over the same queries with 95% bootstrap intervals.

## Phase 4: the agent eval, once
The winning variant against the baseline on `roci-cli eval` (document questions added to the agent suite), Haiku, Sol
and Hydrogen, 3 runs: answer correctness, input tokens per answer, tool calls, cost per question. Kept only if answers
are no worse and input tokens per document question fall by 20% or more.
