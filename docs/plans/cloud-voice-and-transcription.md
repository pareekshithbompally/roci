# Cloud models for Read Aloud and Transcription

Status: done 2026-12-10, in one pass (the two phases below were folded together).

## Goal
A model the user adds on a provider, with audio output ticked, is offered in Read Aloud; with audio input ticked, in
Transcription: the same capability match that puts image-output models in the Image picker. Only the engine in the
middle changes. Everything before it (text to speakable chunks; capture, VAD, parts) and after it (playback, WAV,
Gallery, `generate_audio`; segments, speaker turns, transcript, index) stays as it is. The cloud call goes through
Rig 0.47.1 (`audio_generation`, `transcription`), as images do.

## What exists
| Piece | Where | State |
|---|---|---|
| Capability match per job (`ModelJob::Speak` text→audio, `Transcribe` audio→text) | `core/models/registry/spine.rs` | done, unused for these two |
| Image picker: job records filtered to providers the app can call (`IMAGE_ENGINES`) | `core/models/registry/images.rs` | the pattern to copy |
| Cloud speech through Rig, usage logged | `ai/providers.rs` `generate_speech`, `openai.rs`/`gemini.rs` | built, never called |
| Cloud voice lists | `openai::VOICES`, `gemini::VOICES` | built |
| Cloud credentials | `core/models/registry/credentials.rs` `resolve_speech_model` | built |
| 2,000-char chunking for cloud voices | `core::speech::chunk_speech_text` | built, never called |
| Engine per chunk (`synthesize` closure) | `core::speech::speak_reply`, `render_speech` | system / local only |
| Engine per WAV part (`SpeechAdapter`, `transcribe_part`) | `core/transcription/adapters.rs`, `catalog.rs` | Hex / Apple / on-device only |
| Core needs a model → a trait ai implements, api wires it | ADR 0009 | the seam to use |
| Swift pickers | `DefaultModelsViewModel` | data-driven: list from Rust, store `choice.value` |

Parity rows P572 and P575 (cloud voices in Read Aloud) are still `todo`; this closes them.

## Phase 1: Read Aloud

1. **Engines list.** `core/models/registry`: `SPEECH_ENGINES = ["openai", "gemini"]` beside `IMAGE_ENGINES`, and
   `list_voice_model_records` = `list_job_records(…, ModelJob::Speak)` filtered to it (one shared filter helper for
   both lists, not a copy).
2. **Picker.** `api::list_model_choices(Speak)`: the downloaded voice models (as now) plus those records as choices,
   valued by their model key (`provider::model`). The Swift picker already stores `.model(id: choice.value)`: no
   Swift or FFI change.
3. **Seam.** `core::speech::CloudVoice` (ADR 0009): `speak(engine: &ModelRef, text, voice) -> WAV bytes` and
   `list_voices(engine) -> Vec<VoiceOption>`. `Speech::new` takes `Option<Arc<dyn CloudVoice>>`.
4. **One routing rule.** `core::speech`: one function reads an engine id as System voices, a catalog voice model or a
   cloud model (`parse_model_key`). `speak_reply`, `render_speech`, `describe_voice` and `list_voices` all route
   through it. A cloud engine's chunks come from `chunk_speech_text` (2,000 chars) and its `synthesize` closure calls
   `CloudVoice::speak`, then `samples_of`. `voice_model::speak_chunks` and `build_wav` are reused unchanged.
5. **ai implements it** with the existing `generate_speech` (Rig `audio_generation`, usage logged as `readAloud`) and
   `VOICES`; api wires it when it builds `Backend`.
6. **Result:** Read aloud, Play sample, Save audio and `generate_audio` all speak with the cloud voice, because they
   all call `Speech`.

## Phase 2: Transcription

1. **Engines list.** `TRANSCRIBE_ENGINES = ["openai", "gemini"]` (the providers Rig 0.47.1's clients transcribe for)
   and the `ModelJob::Transcribe` records filtered to it.
2. **Picker.** `list_speech_model_options` adds those records as `SpeechModelOption`s (provider, model, label, ready
   once the provider has a key, `live: false`). Swift already lists whatever comes back.
3. **Adapter.** `SpeechAdapter::Cloud` from `find_speech_adapter` for those providers; `part_seconds` sized under
   the providers' upload limit (OpenAI 25 MB ≈ 13 min of 16 kHz WAV: 600 s). Does not stream, like Hex: meetings and
   dictation already handle a non-streaming engine.
4. **Seam.** `core::transcription::CloudTranscriber` (ADR 0009): `transcribe(engine: &ModelRef, wav, language) ->
   text`. Held in `SpeechEngines` as `Option<Arc<dyn CloudTranscriber>>`; `transcribe_part` calls it and returns
   `TranscriptResult::from_text`, as Hex does. Errors worded like the other adapters' (`describe_cloud_error`).
5. **ai implements it**: new `transcribe_audio` in `openai.rs` / `gemini.rs` on Rig `transcription(…)`, dispatched in
   `providers.rs` like `generate_speech`, credentials from `resolve_speech_model`. Usage: `record_usage` already logs
   audio seconds per provider and model.
6. **Remove the forced reset.** `replace_cloud_speech_choice` (moves a saved cloud choice to local at start) is
   deleted with its call and test; the test `a_cloud_choice_cannot_run_here` becomes "a cloud choice runs through
   the cloud transcriber".
7. **ADR 0016 amended:** on-device stays the default; a cloud model runs only when the user picks it, and its audio
   leaves the Mac. ADR 0009 amended: two more seams.

## Not changed
Settings keys and their shapes, FFI types, Swift views, the chunk text rules, VAD and parts, speaker turns, transcript
saving, search indexing, the `generate_audio` tool.

## Open
- **Other providers.** Rig 0.47.1 also has transcription for Mistral and OpenRouter and speech for MiniMax, but our
  provider files don't build those clients yet. Each is one entry in an engines list plus one adapter function, later.
- **Picker footnote.** Should a cloud transcription model show "Audio leaves this Mac" in its row? That is UI copy,
  so it needs your call. Default: no change.

## Check
`cargo clippy -D warnings` and the core, ai and api tests, once at the end. By hand: pick an OpenAI or Gemini voice,
then play a sample, read a reply aloud, save audio and ask chat for audio. Pick a cloud transcription model, then
dictate and import one audio file.
