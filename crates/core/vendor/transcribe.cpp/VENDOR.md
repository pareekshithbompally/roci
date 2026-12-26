# transcribe.cpp, vendored

Our own copy, built from this folder. Nothing here is sent anywhere.

- **Upstream**: `handy-computer/transcribe.cpp` at `cfa237c2`.
- **ggml**: 1.3.0 (`1b7fc2e9`, `ggml/UPSTREAM`), newer than upstream's at that commit (1.0.0): llama.cpp is built on this same
  ggml and needs it. Upstream's four ggml patches are in `patches/ggml/`; 0002 also covers the HRX backend 1.3.0 adds.
- **Kept**: the files the Rust crates build from (the `include` list in `Cargo.toml`) and the `transcribe-cpp` wrapper.
- **Our changes** (also as files in `../patches/transcribe.cpp/`, to re-apply on the next upstream release):
  1. `ggml-metal`: the residency heartbeat sleeps once its keep-alive runs out.
  2. `transcribe_run_params::vocabulary_boost` / `RunOptions::vocabulary_boost`: per-run vocabulary strength (0 = default).
  3. `candidate_languages`: with no language, Whisper and canary2 detect among these only. canary2 also honours
     `itn` and fills its own-script slot (`<|noromanized|>`) when the vocabulary has one.
- **Updating**: copy the new upstream release over this folder with the same file list, then `git am` the patches. Its
  ggml must be the version llama.cpp needs (`../llama.cpp/VENDOR.md`): the two move together.
