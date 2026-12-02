# 0010. Local models: in-process and llama-server

Status: accepted, 2026-12-02

## Context
On the Mac the old app ran chat, embeddings and voices through a bundled `llama-server` process. In-process llama.cpp (`llama.rs`) ran only on iOS. The brief wants `llama_local` as an in-process Rig model.

## Decision
- `core::models` owns both engines: the in-process registry (memory check, LRU eviction, idle unload), now built on macOS too, and the `llama-server` process (presets, start, stop, embeddings, speech).
- `ai::providers::llama_local` is a Rig `CompletionModel` over the in-process engine.
- `ai::providers::llama_server` talks to the server's OpenAI-compatible API.
- The GPU turn arbiter (`models::gpu`) and GGUF readings stay shared by STT, chat and speech.

## Consequences
The CLI can chat on device with no server running. The Mac app in Phase 2 picks which engine to use per job.
