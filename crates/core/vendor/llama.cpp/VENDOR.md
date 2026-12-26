# llama.cpp, vendored

Our own copy, built from this folder: `llama-server` (`scripts/build-llama-server.sh`) and the in-process engine (`../llama-sys`).

- **Upstream**: `ggml-org/llama.cpp` v1.2.0 (`7b923e60`). No changes of ours.
- **Kept**: `CMakeLists.txt`, `LICENSE`, `cmake`, `common`, `include`, `licenses`, `src`, `tools`, `vendor`, `scripts/ui-assets.cmake`,
  and from `ui/apps/chat` only `CMakeLists.txt`, `sources.cmake`, `ui.cpp.in`, `ui.h.in` and `LICENSE`: the server's build asks for
  them with the web app turned off.
- **ggml**: a link to `../transcribe.cpp/ggml`, so speech and llama.cpp share one ggml. It must be the version in this release's
  own `ggml/CMakeLists.txt` (1.3.0).
- **Updating**: copy the new release over this folder with the same file list, move the shared ggml with it, then compare speech,
  chat and embeddings before and after: vectors that change mean every stored search index is rebuilt.
