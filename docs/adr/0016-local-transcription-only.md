# 0016. Transcription is local only

Status: accepted, 2026-12-02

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
