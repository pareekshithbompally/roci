# 0016. Transcription is local only

Status: accepted, 2026-12-02; amended 2026-12-10 (providers' models when chosen)

## Context
The old app transcribed meetings and dictation with on-device engines (transcribe.cpp: Parakeet, Nemotron ASR, Whisper, Indic), Hex, Apple speech, and also with cloud engines: OpenAI-compatible speech-to-text endpoints (OpenAI, Groq, local servers), OpenAI's real-time stream, and a "multimodal" adapter that sent audio to a chat model. Deepgram and ElevenLabs were already removed by the Phase 1 brief.

## Decision
Transcription is local and on-device only; no cloud service:
- **transcribe.cpp** models (Parakeet, Nemotron ASR, Whisper, Indic), in `core::transcription`.
- **Hex**, another app on the same device, over loopback HTTP, in `core::integrations::hex`.
- **Apple speech** (SpeechAnalyzer) through the `core::transcription::AppleSpeech` trait, which the Mac app implements in Phase 2 through an ffi callback interface (ADR 0002). Nothing of the old Swift adapter is ported to Rust.

Deleted, not ported: the OpenAI-compatible transcription adapter (`sdkStream.ts`, the SDK speech families and their vocabulary hints in `vocabularyHints.ts`), the multimodal adapter (audio to a chat model), and the speech-to-text credential checks they needed.

## Consequences
- No meeting audio leaves the device for transcription.
- `core::transcription` needs nothing from `ai`; the `PartTranscriber` seam in ADR 0009 is not needed.
- A user whose saved transcription choice was a cloud model is moved to the default local engine at first start, with the old choice logged.

## Amendment, 2026-12-10: a provider's model runs when the user picks it
- The transcription picker also lists every model the user added on a provider whose modalities take audio and give
  text (`ModelJob::Transcribe`), ready once the provider has a key. No provider list: Rig decides what runs.
- Picked, it runs as `SpeechAdapter::Cloud`: each part of the existing pipeline (VAD, parts of at most 300 s, under
  Gemini's 20 MB inline and OpenAI's 25 MB uploads) goes to `core::transcription::CloudTranscriber`, which ai implements on the provider's own Rig
  client (Gemini's, else the OpenAI wire in Rig's dialect for it). It doesn't stream, like Hex: meetings and dictation
  transcribe it part by part.
- On-device stays the default, and that part's audio leaves the Mac only for a model the user chose.
- The start-up step that moved a saved cloud choice to the local engine is removed.
