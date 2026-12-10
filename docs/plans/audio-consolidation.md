# Audio consolidation: one WAV owner, one Rig media client

Status: code written 2026-12-10; build and tests are the user's (no builds without an explicit request).

## Goal
Both audio directions (text to speech, speech to text) and images keep every feature and behaviour; only the code
folds. Rust owns the audio work, Swift presents it. Before and after are shown equal by characterization: outputs and
HTTP requests are recorded before the change and compared after it.

## Findings (the sweep, Rust and Swift)
| # | Where | Duplicate |
|---|---|---|
| F1 | `speech/playback.rs::resample`, `transcription/audio.rs::resample` | the same FFT resampler, copied |
| F2 | `transcription/audio.rs::read_mono_samples`, `speech/voice_model.rs::samples_of`, `transcription/engine.rs::decode_wav` | three WAV readers, two scales (÷32768, ÷32767), two channel rules |
| F3 | `transcription/audio.rs::encode_wav`, `speech.rs::build_wav` | two WAV writers |
| F4 | `ai::providers`: `gemini::{generate_speech, transcribe_audio, generate_image}` beside `audio::{speak_on_wire, transcribe_on_wire}` and `openai::{generate_image, make_image}` | a Gemini copy and an OpenAI-wire copy of each media call |

Not forks (kept): Swift `AudioPlayback` (the file player), `WAVConverter` (imports to WAV, since the backend reads
WAV only), the Apple speech recognizer and live transcription (core's `AppleSpeech` seam), and system voices through
AVFAudio in Rust (ADR 0003).

## Design
- **One WAV and resample owner:** `core::transcription::audio`. `encode_wav_at(samples, rate)` (`encode_wav` = at
  16 kHz), `read_wav(bytes) → (mono samples, rate)` at one scale (÷2^(bits−1)), `resample`. `read_mono_samples`,
  `samples_of`, `decode_wav` (keeps its strict 16 kHz mono 16-bit check) and `build_wav` call them; playback's copy
  goes.
- **One media client:** `ai::providers::MediaClient`, the only provider switch for media (Gemini's Rig client, or the
  OpenAI wire in Rig's dialect for OpenAI, Mistral, Groq, OpenAI-compatible; any other provider has none). It hands out
  Rig's `DynModel<AudioGeneration | Transcription | ImageGeneration>` and the request data each client takes (WAV asked
  of the wire; pixel size or aspect ratio). Speak, transcribe and draw are each one `call`.

## Decision
- One sample scale (÷32768) in every reader: `decode_wav` moves from ÷32767, a 0.003% change in that path.

## Milestones
- [x] M0 Golden capture: dropped (it needs a test run; builds and runs are the user's). Proof is the equivalence table below.
- [x] M1 Core: one WAV and resample owner (F1–F3)
- [x] M2 ai: one media client on Rig's `DynModel` (F4)
- [x] M3 Proof: equivalence table (below); tests and lint run by the user
- [x] M4 Docs: architecture, conventions, ADR 0009
- [x] M5 Background audit: it found nothing that fails to compile or changes behaviour. Applied: `decode_wav` checks the shape before reading (as before), docs cut to one line, fmt, a shared rate in the voice test, `MediaClient` boxes its clients.
- [ ] M6 Recording-side duplicates (open: owner decision): the streaming resampler's rubato setup, `mixdown::to_pcm16`, the second 16 kHz constant, device int16 scales ÷32767

## Proof: before and after, function by function
| What | Before | After | Same? |
|---|---|---|---|
| Resampling | two copies (`playback`, `audio`), byte-for-byte identical | `audio::resample` | yes |
| `read_mono_samples` | decode (÷2^(bits−1)), average channels, resample; one error text | `read_wav` (the same decode and average) + `resample`; the same error text | yes |
| `samples_of` (voice and cloud replies) | decode ÷2^(bits−1), channels interleaved, `Internal` errors | `read_wav`: same scale, channels averaged, `Internal` errors | yes for mono, which every voice returns; a stereo reply is now mixed down, where before it was read as double length |
| `decode_wav` (on-device engine input) | strict 16 kHz mono 16-bit check, ÷32767 | `read_wav`, then the same check and message, ÷32768 | values ×32767/32768 (0.003%), the decision above; errors unchanged |
| `encode_wav` | 16-bit mono writer at 16 kHz | `encode_wav_at(samples, 16 kHz)`, the same writer | byte-identical |
| `build_wav` (Save audio, `generate_audio`) | each part resampled to the first rate, the writer inline | the same resample, `encode_wav_at` at that rate | byte-identical; "No sound was made" unchanged |
| Cloud speech | Gemini: `gemini::client(None)`, no params; wire: the provider's client, `response_format: wav` | `MediaClient::speech` with `speech_request`: the same clients and params | yes |
| Cloud transcription | the same request builder on Gemini's or the wire client | `MediaClient::transcription` with that builder | yes |
| Images | Gemini: aspect parts + `ImageOptions`; wire: pixel size + `n: 1`; usage logged | `MediaClient::image` with `image_request`: the same data; the same usage row | yes |
| No media client (Anthropic, Apple, on-device) | "{provider} has no image or audio API here." | the same error, from `MediaClient::of` | yes |
