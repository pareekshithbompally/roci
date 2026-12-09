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

## Why: three defects in the shared hybrid search (`core/search/hybrid.rs`, `index.rs`)
They hit meetings and chats as well as documents.

1. **The keyword leg needs every word.** `build_fts_words` joins every term with AND, so a passage must contain all the
   question's words ("what", "is", "on"…). Measured on the eval's own index:
   - AND: 3 of 130 queries match anything; keyword-only Recall@5 is 0.02.
   - OR (BM25 ranks by term weight, as BM25 is meant to be used): 130 of 130 match; keyword-only Recall@5 is **0.90**.

   Search today runs on its vector leg alone.
2. **One passage per document.** `keep_best_per_owner` keeps each document's top passage only. Documents average 2.4
   passages here (far more for real ones), so an answer in a document's second passage is lost. This fits pronoun (0.25)
   and section (0.60).
3. **A hard vector floor.** `DOCUMENT_MIN_SIMILARITY` 0.5 drops relevant passages below it, and does not stop absent
   queries (12 of 20 still return passages).

## What it means for the plan
- Fix the three defects first (phase 0.5), then re-measure. Structure cuts, contextual passages and the reranker are
  measured on top of a search that works.
- Fixing recall makes search return its full 5 passages (about 2,500 tokens, from 582). The reranker's job, sending
  only the best 3, becomes the cost lever.
- The eval asks whole questions; the agent writes its own `find` queries, usually keywords. Add a keyword-style form
  of each query so both are measured.
