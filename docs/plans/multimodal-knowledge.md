# Plan: multimodal Knowledge (EmbeddingGemma 2, pages as pictures by choice, text reranker)

Status: both phases built (backend in 2.0.1's tree, frontend in v2.0.2, docs/plans/v2.0.2.md item 8). Evidence: `docs/investigations/multimodal-retrieval.md`.

## Decided (owner, 2026-12-10)

- EmbeddingGemma 2 (EG2) replaces Qwen3 Embedding 0.6B for every search vector.
- A file's pages are also embedded as pictures **only when chosen for that file**. Never by default for documents (a
  400-page textbook is ~11 min of GPU at 1.6 s a page on an M2).
- With pictures off, only EG2's text model loads (310 MB). The vision projector (555 MB) loads only for picture work.
- Text pieces always stay. The reranker stays Qwen3 Reranker 0.6B, reading text.
- Two phases: 1 backend, 1 frontend. Audio and "chat sees the page picture" are later.

## UX

### Knowledge: Add (toolbar +) or drop files

1. The system file picker (or a drop) gives the files, as today.
2. Recordings go to meetings, as today, and are left out of what follows.
3. If any picked file is a PDF or an image, a sheet opens before anything is copied:
   - Title "Add to Knowledge", the files listed (icon, name, "N pages" for a PDF).
   - One switch: **Search pages as pictures**. Footnote: "Also finds charts, diagrams and scans. Adds about
     {estimate} of background work." The estimate comes from the page count × the backend's seconds-per-page.
   - Default: on when every file is an image (a photo has no text to find it by), off otherwise.
   - Cancel / Add (default button). Add copies the files with the choice.
4. Text-only files (Markdown, Word, plain text) skip the sheet: nothing to choose.

### A file's page in Knowledge

- The same switch, "Search pages as pictures", in the page's header. On: its pictures are queued. Off: its picture
  pieces are removed at once.
- While pictures are indexing, the existing state line reads "Indexing pictures… 120 of 400".

### Chat: attach

- No sheet; attaching stays one step. A document is kept and searched by its text (as today). An image goes to the chat
  model directly when it takes images (as today). Pictures can be turned on later from the file's Knowledge page.

### What the user never sees

Model names, vector sizes, budgets. Search results look as today: file, page, passage.

## Flow

```
Add ─▶ assets row (meta.pictures) ─▶ indexer, Background
  ├─ text pieces: PDF pages / OCR / text ─▶ FTS at once ─▶ EG2 text vectors (batches of 8)
  └─ if pictures: page rendered by PDFKit, or the image file ─▶ EG2 vision, one per GPU turn ─▶ picture piece
     source Ready when both are done; turning pictures off deletes picture pieces only

Query ─▶ EG2 text vector (Interactive) ─▶ legs: BM25 · text vectors · picture vectors (files) ─▶ RRF
  ─▶ best piece per file page ─▶ a picture hit carries its page's text ─▶ Refine: Qwen3 Reranker reads that text
```

## GPU and memory

| Rule | Why |
|---|---|
| Indexing is `Priority::Background`, a query `Interactive` | Existing turn order: speech → waited-for work → indexing |
| One picture per GPU turn; text stays 8 per turn | A page is 1.6 s (p95 1.8 s); 8 would hold the GPU ~13 s against a chat reply or live speech-to-text |
| Image budget 280 tokens (`mtmd_context_params.image_max_tokens`) | Default budget: 13.8 s and 3.4 GB a page; 280: 1.6 s and 1.9 GB |
| Projector loads on the first picture job, never for text or queries | Text-only EG2 keeps memory at the text model's |
| Model and projector unload on the Embedding role's idle timer and on memory pressure | Existing `rearm_idle`, `watch_memory_pressure` |

## Tool calls

- `find` (documents): unchanged shape. A hit found by a page's picture returns that page's text as the passage, with
  its page number, so every model can read and cite it. The match note says "matched the page's picture" when the
  passage itself doesn't hold the query's words, so the model checks rather than guesses.
- `read`: unchanged.
- Later: a model that takes images gets the page picture with the hit.

## Owners

| Concern | Owner |
|---|---|
| Model files, pinned revision, sizes, hashes | `core::models::catalog` |
| Prefixes (query, passage), text vs picture calls, projector lifetime | `core::models::embedder` (`LocalEmbedder`) over `core::models::engine` |
| Loading, GPU turns, one job per role | `core::models::engine`, `core::models::gpu` |
| llama.cpp + mtmd calls | `llama-sys/shim/llama_shim.cpp` |
| Rendering a PDF page | `core::library::DocumentReader` (PDFKit adapter in the app) |
| What gets embedded, when, and the per-file choice | `core::search::indexer` |
| Storage of pieces and vectors, the picture leg, fusion | `core::search::index`, `core::search::hybrid` |
| Add with the choice, toggle, seconds-per-page | `api::library`, exported by `ffi` |
| Sheet, switch, progress line | `app/Sources/Features/Knowledge` (kit components only) |

## Phase 1: backend

1. Catalog: `embeddinggemma-2` (ggml-org/embeddinggemma-2-GGUF @ 6ea3e3a3…, model + mmproj, hashes checked) replaces
   `qwen3-embedding-0.6b`.
2. Shim: the embedder opens text-only; `llama_shim_embed_attach_projector(embedder, path, image_max_tokens)` adds
   vision on first use; `llama_shim_embed_picture(embedder, bytes, len)` returns one vector via mtmd (as llama-server's
   `/embedding` does).
3. Engine + `LocalEmbedder`: `embed_passages`, `embed_query`, `embed_picture`; prefixes move here from the indexer.
4. Schema v23: `vec_chunks` at 768 with a `picture` metadata column; the FTS insert trigger skips picture pieces;
   `INDEXER_VERSION` bumps so every source re-embeds.
5. Indexer: picture pieces for files with `pictures` on, one per turn; `DocumentReader::render_pdf_page`.
6. Search: a picture vector leg for files; a picture hit takes its page's text.
7. API/FFI: `add_to_knowledge(.., pictures)`, `set_file_pictures(id, on)`, `KnowledgeFile.pictures`,
   `PICTURE_SECONDS_PER_PAGE`.
8. Dead code out: the Qwen3 query instruction, the Qwen reference test, Qwen-only comments.
9. Proof: cargo tests (numbered quality suite rules), a shim-vs-llama-server vector check, `roci-cli retrieval`.

## Phase 2: frontend

Spec + mock of the sheet and the switch for approval (kit components only), then build: the Add/drop sheet, the
switch on a file's page, the progress line, copy in `KnowledgeCopy`. HIG: a sheet with a default button and Cancel,
a `Toggle` with a footnote, no custom controls.

## Open

- Old Qwen3 Embedding folder on upgrade: delete or keep (owner to answer).
