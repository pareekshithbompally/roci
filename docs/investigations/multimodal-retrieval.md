# Investigation: multimodal retrieval (EmbeddingGemma 2) for Knowledge

Date: 2026-12-10. Status: decided (see Decision). Harness and raw results: `~/Programs/custom-user-work/roci-mm-eval/`.

## Question

Should Roci replace Qwen3 Embedding 0.6B with EmbeddingGemma 2 (EG2), so PDFs, images and audio added to Knowledge are
searched by what they show, not only by their extracted text? Is it accurate enough and fast enough on a base Mac?

## Setup (what was actually run)

| Item | Value |
|---|---|
| Machine | Apple M2, 8 CPU cores, 10 GPU cores, 16 GB |
| Runtime | Roci's own `target/llama-server/bin/llama-server` (0.9.0-dev, build 1040, commit 2f16f364), built from `crates/core/vendor/llama.cpp`; `-ngl 99`, one slot |
| Today's embedder | `Qwen3-Embedding-0.6B-Q8_0.gguf` from the app's models folder, `--pooling last`, Roci's query instruction (`search/indexer.rs:43`) |
| Candidate | `ggml-org/embeddinggemma-2-GGUF`: `embeddinggemma-2-Q8_0.gguf` (310 MB) + `mmproj-embeddinggemma-2-Q8_0.gguf` (555 MB); prefixes from the model card (`task: search result \| query:`, `title: none \| text:`) |
| llama.cpp support | `gemma-embedding2` arch (PR #30054, merged 2026-10-06) and images on `/embedding` are in the vendored copy. The server's media marker is random per process unless `LLAMA_MEDIA_MARKER` is set |
| Scoring | Cosine over L2-normalised vectors, vector search only (no BM25, no reranker), so the embedder alone is compared |

## Test sets

| Set | Source | Size | Questions | What it tests |
|---|---|---|---|---|
| Roci text suite | `crates/cli/evals/retrieval` | 30 docs → 105 chunks | 130 with answers | Plain-text search |
| Your PDFs | 12 Knowledge PDFs from roci.db, rendered at 80 dpi | 185 pages | 48 (24 visual, 24 text) | Real files; figure questions |
| InfoVQA | ViDoRe `infovqa_test_subsampled` | 200 infographic pages | 200 | Visual-heavy pages (public benchmark) |
| DocVQA | ViDoRe `docvqa_test_subsampled` | 200 scanned pages | 200 | Only text side measured (see Not done) |

The 48 PDF questions were written by a Claude subagent that viewed each page; each visual question was checked to have its
key terms missing from that page's `pdftotext` output. Page "text" is `pdftotext` for your PDFs and Tesseract OCR for
ViDoRe (Roci uses Apple Vision OCR for images; Tesseract is a stand-in and may be weaker).

## Results: accuracy

### Roci text suite (130 questions, paragraph chunks of ~1,200 chars)

| Embedder | R@1 | R@5 | R@10 | MRR@10 |
|---|---|---|---|---|
| Qwen3-0.6B (today) | 0.415 | 0.885 | 0.962 | 0.624 |
| EG2 | **0.669** | **0.985** | **0.992** | **0.811** |

Not comparable with `retrieval-baseline.md`, which measures the full pipeline (structure cuts, headers, BM25, RRF).

### Your PDFs (48 questions)

| Variant | All R@1 | All R@5 | Visual R@1 | Visual R@5 | Text R@1 | Text R@5 |
|---|---|---|---|---|---|---|
| Qwen3 · page text (today) | 0.646 | 0.896 | 0.458 | 0.833 | 0.833 | 0.958 |
| EG2 · page text | 0.708 | 0.938 | 0.458 | 0.875 | 0.958 | 1.000 |
| EG2 · page image @280 tokens | **0.896** | **1.000** | **0.875** | **1.000** | 0.917 | 1.000 |
| EG2 · text ⊕ image (RRF) @280 | 0.833 | 1.000 | 0.667 | 1.000 | **1.000** | 1.000 |
| EG2 · text+image in one input @280 | 0.688 | 0.979 | 0.583 | 0.958 | 0.792 | 1.000 |

One vector table ranked by raw cosine (each page's better piece, text or picture; how `vec_chunks` works today):
R@1 0.833 overall, 0.708 figure questions, 0.958 text questions. EG2's text and picture similarities sit on the same
scale (mean cosine to the right page: text 0.742, picture 0.737), so neither kind drowns the other, but picture alone
(0.896) still beats it: search should read the two lists apart and fuse them with tuned weights.

Putting the page text and picture into one input (one vector) is worse than the picture alone (0.688 vs 0.896 overall),
so pages get two separate vectors, not one combined. Speed of the combined input: p50 1,813 ms a page.

Figure questions: R@1 0.458 → 0.875 with page images. Text questions are already near the ceiling with EG2 text.

### InfoVQA (200 questions)

| Variant | R@1 | R@5 | R@10 | MRR@10 |
|---|---|---|---|---|
| Qwen3 · OCR text (today) | 0.350 | 0.510 | 0.575 | 0.418 |
| EG2 variants | pending: appended when the run finishes | | | |

## Results: speed and resources (M2, per item, from `ps` and `ioreg` sampled every 0.25 s)

| Work | Model | p50 | p95 | Peak RSS | GPU mean | Peak GPU mem |
|---|---|---|---|---|---|---|
| Query | Qwen3 | 21–106 ms | 32–230 ms | 1.6 GB | 66–91% | 2.5–3.2 GB |
| Query | EG2 | 28–34 ms | 43–74 ms | 1.0 GB | 67–75% | 1.6–2.8 GB |
| Text chunk (suite) | Qwen3 | 111 ms | 150 ms | 1.6 GB | 95% | 2.7 GB |
| Text chunk (suite) | EG2 | 183 ms | 274 ms | 1.0 GB | 92% | 2.7 GB |
| PDF page text (yours) | Qwen3 | 367 ms | 1,826 ms | 1.6 GB | 76% | 3.2 GB |
| PDF page text (yours) | EG2 | 204 ms | 431 ms | 1.0 GB | 96% | 1.8 GB |
| Infographic OCR text (~4,600 tokens) | Qwen3 | 6,531 ms | 7,770 ms | 1.7 GB | 100% | 3.9 GB |
| Page image, default budget (~1,000 tokens) | EG2 | 13,842 ms | 15,440 ms | 1.1 GB | 99% | 3.4 GB |
| Page image `--image-max-tokens 280` | EG2 | **1,572 ms** | 1,801 ms | 1.0 GB | 99% | 1.9 GB |
| Page image `--image-max-tokens 70` | EG2 | 265 ms | 999 ms | 1.0 GB | 69% | 2.5 GB |

Load time: Qwen3 1.2 s, EG2 with vision and audio 1.8–5.6 s (first load includes file cache). EG2's server, with all
encoders, idles at ~1.0 GB RSS against Qwen3's 1.6 GB. CPU stays low (2–30%) during image work; it is GPU-bound.
At 280 tokens a 50-page PDF indexes in ~80 s of background GPU time.

## Decision

1. **Replace Qwen3 Embedding 0.6B with EmbeddingGemma 2.** Better on text (suite R@1 0.415 → 0.669) and on your PDFs, less
   RAM, same runtime. Costs a one-time re-index.
2. **Embed every PDF page and Knowledge image as a picture too, at `--image-max-tokens 280`.** Figure questions on your
   PDFs go R@1 0.458 → 0.875; ~1.6 s a page in the background. Keep the page text pieces as well and fuse by rank: text
   questions reach R@1 1.000 with both.
3. **Keep Qwen3 Reranker 0.6B (text) for now.** Not re-measured here; the image reranker is the next test (see below).
4. **Audio:** embed with EG2 and transcribe, per the agreed rule; not measured here (see Not done).

Open point for the build: on figure questions RRF (0.667) is below image alone (0.875), while on text questions it is
best. The fusion weights need tuning against this set before shipping; the image-only and text-only lists both stay.

### Why each page is embedded as a picture

The answers to the 24 figure questions are in charts, diagrams, tables drawn as images and screenshots; their key terms
are absent from the page's extracted text (checked per question). No text model can find what the text does not hold:
Qwen3 and EG2 both score R@1 0.458 on them from text. The page as a picture scores 0.875 (R@5 1.000).

| Figure questions (24) | R@1 | R@5 |
|---|---|---|
| Page text · Qwen3 (today) | 0.458 | 0.833 |
| Page text · EG2 | 0.458 | 0.875 |
| Page picture · EG2 @280 | **0.875** | **1.000** |

The text pieces stay too: text questions score 0.958 from text, 0.917 from the picture and 1.000 with both; keyword
search (names, invoice numbers) needs text; chat models without image input read the text. Cost of the picture: one
768-float vector (3 KB) and ~1.6 s of background GPU time per page. Decision: one picture vector per PDF page and per
Knowledge image, beside the existing text pieces.

### Why the reranker stays text-only for now

Measured: nothing about rerankers in this run (models downloaded, `rerank.py` ready, not run). Known from earlier work:
Qwen3 Reranker 0.6B lifts full-pipeline R@1 0.67 → 0.85 but adds ~3 s a search, so Refine results is off by default
(`retrieval-quality.md`). Reasons not to switch to an image reranker without measuring it:

- Qwen3-VL-Reranker-2B is ~3× the parameters (Q8 1.8 GB + 445 MB projector) and would read 20 page pictures per search;
  its latency on an M2 is unmeasured.
- The first stage already finds every answer on your PDFs within the top 5 (R@5 1.000 with page pictures); a reranker
  can only move R@1 (0.875 on figure questions, 0.896 overall).
- Only community GGUF conversions exist (no ggml-org one), and some Qwen reranker conversions are known to return
  near-zero scores, so its output needs checking first.

Next test: run `rerank.py` (both rerankers, top 20, 50 questions a set) and adopt the
VL reranker only if it raises figure-question R@1 within an acceptable search time.

## Not done, and why

- COCO photos, ESC-50 sounds, LibriSpeech speech: fetched and prepared, not embedded with EG2 (run cut for time after the
  vision budget finding). Sanity check only: 7 of 8 COCO captions found their own photo first.
- DocVQA, ArxivQA and TabFQuAD with EG2: not run (same reason). Qwen3 text vectors for them are cached.
- Rerankers (Qwen3 Reranker 0.6B, Qwen3-VL-Reranker-2B): models downloaded, `rerank.py` written, not run.
- The 70-token budget's accuracy on your PDFs: pending in the same run as InfoVQA.
- Answer quality (sending the page image to a chat model): not measured; needs a paid model.

## Reproduce

`~/Programs/custom-user-work/roci-mm-eval/`: `fetch.py` and `prep_audio.py` (data), `harness.py` (server, sampler,
metrics), `run.py embed|score`, `bench_vision.py` (image budget), `focused.py` + `score_focused.py` (the deciding run),
`rerank.py`. Results JSON, per-query rankings and server logs in `results/`.
