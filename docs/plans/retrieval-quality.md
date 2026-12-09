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
Recall@5 0.52, and two defects in the shared hybrid search: the keyword leg needs every word (3 of 130 queries match;
with OR, keyword-only Recall@5 is 0.90), and a hard vector floor. (Documents already return passages, not one per
document.)

## Phase 0.5: fix the two defects, re-measure (best practice, sources below)
| Piece | Change | Why |
|---|---|---|
| Keyword leg | Quote each term, drop a short list of function words ("what", "is", "the"), join with OR; BM25 ranks | AND over a whole question matches nothing; OR with BM25 is the standard pattern for natural-language queries |
| Candidates | Each leg fetches a deeper pool (about 50) before fusion | Fusion needs room to agree; RRF is insensitive to its k (60 kept) |
| Fusion | Reciprocal rank fusion, unchanged | Rank-based, so BM25 and vector scales never need calibrating; scores drift as the library grows |
| Passages | Library search already returns passages; measure a cap of 2 per document | A cap keeps one long document from crowding the rest; kept only if the numbers say so |
| Floor | The hard vector floor goes; noise is cut at the end instead (phase 3: reranker score plus "did any keyword match") | A fixed raw-score cutoff drifts and today still lets 12 of 20 no-answer queries through |
| Eval | Add a keyword-style form of every query (as the agent writes them) and an abstention measure on absent queries | Both forms are real; an eval without unanswerable queries can't measure noise |

Result: Recall@5 0.52 → 0.93 on questions, 0.50 → 0.90 on keywords (A: OR keyword leg, B: no floor; C, a per-document
cap, dropped at -5 points). Every no-answer query now returns passages: phase 3 handles it.

Phases 1–2 result: structure cuts and "Document › Section" headers kept: Recall@1 0.54 → 0.67, Recall within 1,000
tokens 0.79 → 0.95, tokens for the top 5 2,018 → 530. Model-written headers (2b) skipped. Next: the reranker.

Phase 3 result: Qwen3-Reranker 0.6B lifts Recall@1 0.67 → 0.85 and Recall@3 0.86 → 0.96 but takes about 3 s a search
through llama-server; jina-reranker-v1-tiny is fast (107 ms) but worse than none. No reranker can say "nothing fits" on
near-miss questions. Decided: Qwen3-Reranker in-process behind a Default Models switch, Refine results, off by default (in-app,
a pool of 20: Recall@1 0.67 → 0.85, about 2 s a search). Match strength tells the agent when passages may not answer.

## Phase 1–3: each variant, run against the same queries on its own fresh data folder
Gates, set before any work:
| Variant | Kept only if |
|---|---|
| S | Recall@5 +3 points overall, no kind worse |
| C 2a | Recall@5 +5 points on section and pronoun queries, no overall drop |
| C 2b | Beats 2a by 3 points, else dropped |
| R | Recall@3 with R ≥ the baseline's Recall@8, p95 latency added ≤ 300 ms |

Comparisons are paired over the same queries with 95% bootstrap intervals.

Notes from the evidence:
- S: the evidence for structure cuts is mixed; Markdown-aware splitting wins a few points with Qwen3-Embedding 0.6B,
  fixed size stays a strong baseline. It stays gated, and it is free.
- C: Anthropic measured top-20 retrieval failures down 35% with contextual embeddings, 49% adding contextual BM25, 67%
  adding a reranker. The header goes into both the vector and the keyword index.
- R: Qwen3-Reranker 0.6B scores each passage 0–1 (relevant about 0.99, unrelated under 0.01 in its examples).
  llama.cpp's rerank endpoint takes `top_n` and has no threshold, so the cut is ours; some GGUF conversions return
  near-zero scores on mainline llama.cpp, so the model file is checked first. Rerankers score the least-bad passage
  high when nothing fits, so abstaining uses the score and whether any keyword matched, calibrated on absent queries.

Sources: Elastic, hybrid retrieval and RRF; Anthropic, Contextual Retrieval; SQLite FTS5 hybrid practice; RAGit and
chunking benchmarks; Qwen3-Reranker GGUF cards; "Towards Trustworthy Reranking" (arXiv 2402.12997).

## Phase 4: the agent eval, once
The winning variant against the baseline on `roci-cli eval` (document questions added to the agent suite), Haiku, Sol
and Hydrogen, 3 runs: answer correctness, input tokens per answer, tool calls, cost per question. Kept only if answers
are no worse and input tokens per document question fall by 20% or more.
