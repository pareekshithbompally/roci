# 0009. Core work that needs a model goes through traits ai implements

Status: accepted, 2026-12-02

## Context
Core can't depend on ai. Some core pipelines need an LLM: transcribing with a chat model that hears audio, and analysing a meeting into a summary, to-dos and categories.

## Decision
- Core defines the trait it needs (for example `core::transcription::PartTranscriber`) and ai implements it with a provider. api wires the two together when it builds `Backend`.
- Meeting analysis is an `ai::structured` call that api runs after transcription and saves through core::meetings.
- Speech-to-text engines that are plain HTTP or local (OpenAI-compatible, OpenAI realtime, Hex, transcribe.cpp) stay in core::transcription.
- Embeddings stay in core::models (local Qwen3-Embedding through llama.cpp), because search needs them.

## Consequences
Core has no model-provider code; ai has no SQL.
