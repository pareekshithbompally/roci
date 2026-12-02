# 0009. Core work that needs a model goes through traits ai implements

Status: accepted, 2026-12-02

## Context
Core can't depend on ai. One core pipeline needs an LLM: analysing a meeting into a summary, to-dos and categories. (Transcribing with a chat model that hears audio was the other; ADR 0016 removes it.)

## Decision
- Where core needs a model, it defines a trait and ai implements it; api wires the two together when it builds `Backend`.
- Meeting analysis is an `ai::structured` call that api runs after transcription and saves through core::meetings.
- Speech-to-text is local only and stays in core (ADR 0016).
- Embeddings stay in core::models (local Qwen3-Embedding through llama.cpp), because search needs them.

## Consequences
Core has no model-provider code; ai has no SQL.
