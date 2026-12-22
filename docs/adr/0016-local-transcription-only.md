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

## Amendment, 2026-12-22: one pipeline, models described by data
- `CloudTranscriber` takes a `PartRequest` (audio, every language spoken, the terms as a list) and answers with timed
  text when the model gives times. `describe` gives a model's `CloudProfile`: how it takes terms, and the longest part it hears in full
  (30 s for OpenAI's GPT speech models, which drop most of a longer one; else 300 s).
- Every engine's words pass one check (`output_check`), and a faulty part is heard again. A part that only read the
  vocabulary back is heard again without it, which tells an echo from a name truly said.
- The phases are in `docs/plans/transcription-pipeline.md`.
- Gemini transcribes through Rig's Interactions API, for its `custom_vocabulary` and `language_codes`: Rig's own transcription
  request adds a system instruction, which the transcribe models refuse. Every request says `store: false`, since Google otherwise keeps the
  audio. The languages are named only when Gemini documents all of them.
- OpenAI's `gpt-transcribe` gets `keywords` and `languages`; the models before it (shut down 2027-02-26) keep the prompt and one language.
- Live and final follow the same rules. A provider's refusal (`Error::Refused`) or setup to do ends live after one part, and the recording is
  transcribed at Stop; a lost connection or a provider that is down leaves a gap and live goes on. Gemini's profile says it doesn't go
  live, since live's short parts would use up the day's requests. A finished stream that fails the output check is transcribed again from
  the recording.
- Who spoke doesn't depend on live text: chunks with no words go through the on-device speech detector, and its spans label the transcript
  made at Stop. They are kept in memory until the next recording starts.
