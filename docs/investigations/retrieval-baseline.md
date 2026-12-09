# Investigation: retrieval baseline (2026-12-09)

`roci-cli retrieval` on `crates/cli/evals/retrieval` (30 synthetic documents, 150 labelled queries), today's search,
the `find` tool's own `search_documents`, top 10. No model calls.

## Baseline
| Kind | n | Recall@1 | Recall@3 | Recall@10 | MRR@10 |
|---|---|---|---|---|---|
| exact | 25 | 0.52 | 0.52 | 0.52 | 0.52 |
| paraphrase | 30 | 0.47 | 0.50 | 0.50 | 0.48 |
| section | 20 | 0.40 | 0.60 | 0.60 | 0.50 |
| pronoun | 20 | 0.15 | 0.25 | 0.25 | 0.20 |
| table | 20 | 0.45 | 0.65 | 0.65 | 0.53 |
| multi | 15 | 0.37 | 0.60 | 0.60 | 0.80 |
| **all** | 130 | **0.40** | **0.52** | **0.52** | **0.49** |

- Absent queries: 12 of 20 return passages anyway.
- Latency: p50 39 ms, p95 43 ms.
- Tokens the agent reads per search: 582.
- Recall is flat from 3 to 10: search returns 1–3 passages, never more.

## Why: two defects (a third suspected, then ruled out) in the shared hybrid search (`core/search/hybrid.rs`, `index.rs`)
They hit meetings and chats as well as documents.

1. **The keyword leg needs every word.** `build_fts_words` joins every term with AND, so a passage must contain all the
   question's words ("what", "is", "on"…). Measured on the eval's own index:
   - AND: 3 of 130 queries match anything; keyword-only Recall@5 is 0.02.
   - OR (BM25 ranks by term weight, as BM25 is meant to be used): 130 of 130 match; keyword-only Recall@5 is **0.90**.

   Search today runs on its vector leg alone.
2. ~~One passage per document.~~ Corrected on a closer read: a library-wide document search is in passages mode
   (`SearchQuery::passages`), so it already returns every matching passage; one-per-owner applies to meetings and chats.
   Recall is flat past 3 because the AND keyword leg and the vector floor leave only 1–3 passages.
3. **A hard vector floor.** `DOCUMENT_MIN_SIMILARITY` 0.5 drops relevant passages below it, and does not stop absent
   queries (12 of 20 still return passages).

## What it means for the plan
- Fix the two defects first (phase 0.5), then re-measure. Structure cuts, contextual passages and the reranker are
  measured on top of a search that works.
- Fixing recall makes search return its full 5 passages (about 2,500 tokens, from 582). The reranker's job, sending
  only the best 3, becomes the cost lever.
- The eval asks whole questions; the agent writes its own `find` queries, usually keywords. Add a keyword-style form
  of each query so both are measured.

## Phase 0.5 result (same eval, two forms: the whole question, and the keywords the agent sends)
| Search | Form | Recall@1 | Recall@3 | Recall@5 | Recall@10 | MRR | Tokens per search | No-answer queries returning passages |
|---|---|---|---|---|---|---|---|---|
| Before | question | 0.40 | 0.52 | 0.52 | 0.52 | 0.49 | 582 | 12/20 |
| Before | keywords | 0.46 | 0.50 | 0.50 | 0.50 | 0.52 | 475 | 11/20 |
| A: keyword leg ORs meaningful words, pool of 50 | question | 0.52 | 0.83 | 0.90 | 0.94 | 0.72 | 2,005 | 19/20 |
| A + B: no vector floor (kept) | question | 0.54 | 0.85 | **0.93** | 0.98 | 0.74 | 2,017 | 20/20 |
| A + B (kept) | keywords | 0.50 | 0.80 | **0.90** | 0.97 | 0.70 | 2,025 | 20/20 |
| A + B + C: at most 2 passages per document (dropped) | question | 0.54 | 0.83 | 0.88 | 0.91 | 0.72 | 2,010 | 20/20 |

- Kept A and B; dropped C (it cost 5 points: the answer is often a document's third passage).
- Latency p95 33–45 ms. Core, AI and API tests pass (614).
- Open, for phase 3: every no-answer query now returns passages, and the agent reads about 2,000 tokens per search.
  The reranker's top 3 and its no-answer check address both.

## Phases 1–2 result: structure cuts (S) and contextual headers (C 2a)
A new measure, Recall within a token budget, compares variants fairly when passage sizes change.

| Search | Form | Recall@1 | Recall@5 | MRR | @500 tokens | @1,000 | @2,000 | Tokens for top 5 |
|---|---|---|---|---|---|---|---|---|
| A + B (committed before) | question | 0.54 | 0.93 | 0.75 | 0.54 | 0.79 | 0.90 | 2,018 |
| + S: cut at headings | question | 0.46 | 0.83 | 0.65 | 0.80 | 0.90 | 0.92 | 481 |
| + S + C: each piece headed "Document › Section" (kept) | question | **0.67** | 0.92 | **0.81** | **0.89** | **0.95** | 0.96 | **530** |
| + S + C (kept) | keywords | 0.65 | 0.91 | 0.78 | 0.87 | 0.95 | 0.95 | 531 |

- S alone loses paraphrases (small sections lose context) but finds far more per token; the header restores the
  context: pronoun questions 0.85 → 1.00, paraphrase 0.83 → 0.70 (the one weak kind left, the reranker's target).
- C 2b (a model-written line per piece) skipped: the on-device model isn't available to the CLI, and 2a already clears
  its gate.
- Limits: headings come from Markdown and text; a PDF or Word document arrives without heading marks, so its pieces are
  headed by the document's name only.

## Phase 3 result: rerankers (measured through llama-server, `roci-cli retrieval --rerank`; not built into the app)
Search's top 30 reordered by the reranker, on the structure-and-header index.

| | Recall@1 | Recall@3 | Recall@3 keywords | MRR | Latency p50 |
|---|---|---|---|---|---|
| No reranker | 0.67 | 0.86 | 0.85 | 0.81 | 40 ms |
| jina-reranker-v1-tiny-en, 33M, FP16 | 0.60 | 0.81 | 0.77 | 0.76 | 107 ms |
| Qwen3-Reranker-0.6B, Q8_0 | **0.85** | **0.96** | **0.91** | **0.94** | 2,995 ms |

- The tiny reranker is worse than no reranker: rejected.
- Qwen3-Reranker clears the accuracy gate (its Recall@3 0.96 beats search's Recall@10) and fails the latency gate
  (300 ms) tenfold in this setup (llama-server, 30 passages, untuned).
- Neither can say "nothing fits": Qwen3 scores the least-bad passage of a near-miss question high (0–5% of absent
  questions fall below any threshold from 0.01 to 0.5). Abstention needs another signal.

## Match strength (the "nothing fits" signal), calibrated on the eval
`search/strength.rs` judges the first 3 passages: the share of the query's terms they hold, their closeness in meaning,
and whether an exact term (an ID, a number) is missing. The find tool prints it above the passages.

- Near-miss questions (on topic, fact absent) share most of the question's words: coverage median 0.67 against 0.80
  for answered ones, and similarity overlaps. No cheap signal says "not there" for them, as the literature warns.
- What separates: **strong** (coverage ≥ 0.85, similarity ≥ 0.60) is never given to a question without an answer
  (0/20, both forms) and to 34–38% of answered ones. Partial means "check that a passage states it". Weak (coverage
  < 0.5 and similarity < 0.5) never fires on a search that found its answer.

## Refine results, in the app (Qwen3 Reranker 0.6B in-process, a pool of 20; `roci-cli retrieval --refine`)
| | Recall@1 | Recall@3 | Recall@5 | MRR | Latency p50 / p95 |
|---|---|---|---|---|---|
| Off (questions) | 0.67 | 0.86 | 0.92 | 0.81 | 44 / 48 ms |
| On (questions) | **0.85** | **0.95** | 0.96 | **0.93** | 2,047 / 2,524 ms |
| On (keywords) | 0.77 | 0.91 | 0.95 | 0.88 | 2,107 / 2,421 ms |

Settings › Default Models › Search: one "Search models" download (Qwen3 Embedding 0.6B and Qwen3 Reranker 0.6B), and
Refine results (off by default; its footer says it runs one more model and adds a second or two per search).
