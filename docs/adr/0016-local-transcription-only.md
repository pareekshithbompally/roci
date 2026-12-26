# 0016. Transcription is local only

Status: accepted, 2026-12-02; amended 2026-12-10 (providers' models when chosen), 2026-12-22 and 2026-12-23 (live sessions)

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

## Amendment, 2026-12-23: a provider's model may stream
- `CloudProfile::session_limit` says how long one live session may last; None is a model that doesn't stream, and it goes live in chunks as
  before. OpenAI, Gemini, Mistral, Deepgram, AssemblyAI and ElevenLabs have models that stream; the last three are new providers, for
  speech to text alone. Of Mistral's, only `voxtral-mini-transcribe-realtime-3-1` is documented to say when a turn's words are all out,
  so its older realtime models go live in chunks.
- `CloudTranscriber::open_session` gives a `CloudSession`, and `transcription::cloud_live` makes a `LiveStream` of it, so meetings and
  dictation use it as they use Apple speech. A meeting opens two sessions, one for each side.
- Every provider's session is the one `ai::providers::live::LiveSession`: the socket, 100 ms audio messages, resampling, turns, the wait for the
  final words, silence every 5 s while a recording is paused. A provider's file implements `LiveProtocol`, which holds only its messages, and
  gives the session's address, settings and key. The socket and the uploads are Rig's (`rig-tungstenite`, `rig-reqwest`), which has no live
  transcription of its own as of 0.47.2.
- Words show as they come, so a turn ends only to settle them, by one rule for every provider (`cloud_live::TurnRule`, on the recorder's own
  pause finder, `recording::PauseSegmenter`). A provider writes each turn as sentences of its own, so one cut where the speaker stops to think
  reads broken. A meeting's turn ends after 2.5 s of silence, from 20 s at a pause, at 30 s in any case; a dictation is one turn for its first minute.
  The speech detector checks it first: audio without speech ends no turn.
- Every engine's stream goes through the same `live_streams` and `meeting_live`, and settled lines and words still being revised become
  paragraphs by the final transcript's rule (`turns`): words still being revised lose the speakers' echo as
  settled ones do, a line starts where its words began, and words said over the speakers stay when their echo goes (`echo`).
- A stream moves to a new session at the first pause after 50 minutes, or 8 for Gemini, which ends one after 10.
- The live models take no uploads, except Deepgram's. A recorded part (the transcript made at Stop, a dictation whose stream was lost) goes to
  the same provider's model for recordings: `gpt-transcribe`, `gemini-transcribe-1`, `voxtral-mini-transcribe-3-1`, `universal-3-6-pro`,
  `scribe_v3` or `scribe_v2`.
- AssemblyAI and ElevenLabs have no list of their speech models, so their files name the documented ones.
- A session that fails isn't reopened: the recording is transcribed at Stop, as for any stream.

## Amendment, 2026-12-26: every upload is a Rig model
- An upload Rig has no format for is a `transcriber::UploadWire`, Rig's own `Wire`, as a voice's is a `SpeechWire`. A provider's file gives its address, headers, fields and how its reply reads. Rig sends it and reads its errors. Nothing in `ai` sends an upload itself. The `Transcriber` trait and this wire are in `providers::transcriber`, beside `providers::speaker`; `providers::audio` keeps `CloudAudio`.
- Mistral (Rig names a list `name[]`), Deepgram, AssemblyAI and ElevenLabs (not in Rig) and xAI (Rig has an address xAI doesn't) use it. OpenAI, Groq and Gemini go through Rig's own models.
- xAI is a provider of the catalog. Its own list leaves out its speech models, so its file adds them: hearing by its documented id, speaking by Rig's (`tts-1`), as xAI's speech takes no model id.
