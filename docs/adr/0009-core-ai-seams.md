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

## Amendment, 2026-12-10: cloud audio
- `core::speech::CloudVoice` (Read Aloud) and `core::transcription::CloudTranscriber` (one part, ADR 0016) are two more
  seams. ai implements both in `providers::audio::CloudAudio` on `providers::MediaClient`, the one provider switch for media (Gemini's Rig client, else the OpenAI wire in Rig's dialect), whose operations are Rig's `DynModel`; images use it too; api passes it
  to `Speech` and `SpeechEngines`. Core still has no provider code.
- `ai::providers` keeps one file per provider; model lists (`listing`), image generation and tool files (`media`),
  the media client (`media_client`) and cloud audio (`audio`) sit beside them, so no file in it passes 1,000 lines.
- 2026-12-22: `audio` holds the `Transcriber` trait. A provider whose speech models differ from its defaults implements it
  in its own file; shared code never names a provider's model.
