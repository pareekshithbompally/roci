# Models and voices: one capability rule, one speech contract

Status: spec, awaiting approval 2026-12-10. Two phases: **Phase 1** capabilities (takes → gives · can) and declared
outputs; **Phase 2** Read Aloud, one contract for every voice (timings and highlights alike). Mock (Phase 1):
`docs/plans/model-capabilities-mock.html`.

# Phase 1: capabilities

## Problem
- Outputs are never shown: Rust's `ModelFeature` lists inputs (Vision, Audio, Video, PDF), Tools and Thinking only, so a
  voice or image model shows nothing of what it makes.
- The waveform means audio input only, so a model that hears and one that speaks look the same.
- Only inputs can be declared: the ⋯ corrections are Vision, Audio input, PDF input, Tools, Thinking. A user can't say
  a model gives audio or images, so a declared voice never reaches the Speech picker (a `tts` model saved with
  `audio: true` is marked as hearing audio).
- Model menus rebuild their facts in Swift (`ModelWords.facts`), already out of step (no Video; "Audio" for "Audio
  input").

## Design
One rule, read the same everywhere: **takes → gives · can**.

| Group | Items | Glyph |
|---|---|---|
| Takes (input) | Text, Image, Audio, Video, PDF | `text.alignleft`, `photo`, `waveform`, `film`, `doc` |
| Gives (output) | Text, Image, Audio, Vector | `text.alignleft`, `photo`, `waveform`, `point.3.connected.trianglepath.dotted` |
| Can | Tool calling, Thinking | `wrench.and.screwdriver`, `brain` |

Separators: `arrow.right` between Takes and Gives, `·` before Can, both tertiary. A guessed item is tertiary and named
"(estimated)". An empty group is left out with its separator; a model with no known facts shows nothing.

## Sites
| # | Site | Today | After |
|---|---|---|---|
| 1 | Settings › Providers › a provider's saved models | `ProviderWords.features` line | `CapabilityWords.line` |
| 2 | Add Model rows | `FeatureIcons` | `CapabilityIcons` |
| 3 | Model menus (chat model, Default Models pickers) | `ModelWords.facts` (Swift's own list) | `CapabilityWords.line`, then marks (Live) |
| 4 | Model ⋯ corrections | Vision, Audio input, PDF input, Tool calling, Thinking | sections Takes (Image, Audio, PDF), Gives (Text, Image, Audio), Can (Tool calling, Thinking) |
| 5 | On this device › info popover | no capabilities | unchanged |

## Ownership
- **Rust (owner):** `list_features` becomes `list_capabilities(profile) → ShownCapabilities { takes, gives, can }`, each
  item with its `guessed` flag, from one ordered rule list (as `FEATURES` is today). `ModelOverrides` gains
  `text_output`, `image_output`, `audio_output` (stored `textOutput`, `imageOutput`, `audioOutput` beside the old keys,
  ADR 0015); the profile applies them to `output` as the input corrections apply to `input`. Corrections take one
  `Capability` (a modality in Takes or Gives, or an ability). `ModelChoice.profile` carries the same
  `ShownCapabilities`, so pickers read Rust's list, never their own.
- **FFI:** the new types replace `ShownFeature` / `ModelFeature`.
- **Swift (presentation):** the kit's `CapabilityIcons` (replaces `FeatureIcons`) draws the groups; `CapabilityWords`
  names and symbols them and makes the text line. `ProviderWords.features`, `ProviderWords.icons`,
  `ProviderWords.symbol/feature`, `ProviderWords.correctable` and `ModelWords.facts` go.
- **Effect:** declaring Gives Audio or Gives Image puts a model in the Speech or Images picker; Takes Audio in
  Transcription; one place decides what is shown.

## Phase 1 milestones
- [x] 1.1 Rust: capabilities list, output overrides, corrections by capability
- [x] 1.2 FFI and Swift client types
- [x] 1.3 Kit: `CapabilityIcons`, `CapabilityWords`; previews
- [x] 1.4 Sites 1–4
- [ ] 1.5 Audit; the user builds

# Phase 2: Read Aloud, one contract

## Research (2026-12-10)
| Engine | Audio | Word timings |
|---|---|---|
| macOS system voices (AVFAudio) | `write(_:toBufferCallback:)` renders buffers (macOS 10.15+) | **Native**: `write(_:toBufferCallback:toMarkerCallback:)` (macOS 13+) gives `AVSpeechSynthesisMarker`s, `mark` `.word`/`.sentence`/…, each with `textRange` (NSRange in the utterance) and `byteSampleOffset` into the audio; live speaking also reports `speechSynthesizer(_:willSpeakRangeOfSpeechString:utterance:)` |
| Local voice models (Soprano, Chatterbox on llama.cpp) | WAV per chunk | **None** |
| Cloud through Rig (`AudioGenerationResponse`) | `audio` bytes | **None** in Rig's response: `audio`, `usage`, `raw` (provider metadata) only |
| OpenAI `/audio/speech` (gpt-4o-mini-tts) | audio | **None** documented; word timestamps exist only on transcription |
| Gemini speech generation | one audio part | **None**; a public feature request asks for it; Gemini's transcription does give word offsets |
| Mistral Voxtral TTS | base64 `audio_data` | **None** documented (Rig has no Mistral speech wire either) |
| Others (ElevenLabs, Cartesia, Typecast…) | audio | Some return character or word alignment; not in Rig |

So timings are native for system voices only. Every other engine needs them derived, and Roci already has the means:
its on-device transcription returns timed words.

## How the old app did it (checked in its source, `3493f69c`)
- Every engine read the reply as **sentence-packed chunks** from Rust (`tts_chunks`): up to 240 characters for system
  and downloaded voices, 2,000 for cloud voices (one request each, under OpenAI's 4,096 limit).
- Each chunk was announced as its audio began (`tts://chunk` `{ id, text }`; cloud chunks from the webview's own loop).
- The highlight was **the chunk being spoken**: the webview found the chunk's text in the rendered reply
  (`findTextRange`, whitespace and dropped markup ignored, searching on from the last match so a repeated sentence
  lights in order) and marked it with the CSS Custom Highlight API (`::highlight(read-aloud)`).
- No word timings from any engine, Apple's included. So: one sentence or two lit for system and local voices, a
  paragraph-sized block for cloud voices.

## Problem today
- Speaking and saving are separate paths per engine: system voices speak through AVFAudio's own player; voice models
  and cloud voices synthesize, then play through Roci's player (`playback`).
- Progress is per chunk (`Event::SpeechChunkStarted { index, text }`), as the old app's; Apple's word ranges go unused.
- Cloud chunks are 2,000 characters, so a cloud voice would light a whole paragraph.
- Saved audio (`AudioFacts`) keeps the text and voice, no timings, so Gallery can't follow along.
- The Read Aloud button and highlight in chat are not built yet (parity P569, P570).

## The contract (Rust owns it)
- **One voice contract:** every engine turns one chunk of speakable text into a `SpokenChunk { samples, rate, marks }`;
  a mark is a range of that chunk's text with its start in the audio, and says its unit (`Word` or `Sentence`) and
  where it came from (`Native`, `Measured`). No engine plays audio itself.
- **Chunks are sentences, for every engine:** one sentence per chunk (short ones packed to a minimum so a fragment
  isn't a request of its own), local and cloud alike. Each chunk's start is then a sentence mark at no cost: cloud and
  local voices highlight sentences out of the box, as Apple-free engines can. Cloud requests become per sentence; the
  next one is fetched while the current one plays, as chunks already are.
- **Default (as engines give it):** system voices give word marks natively (AVFAudio's marker callback); local and
  cloud voices give sentence marks (their chunks). Nothing extra runs.
- **The switch, off by default: "Highlight each word"** in AI › Default Models › Speech, the row under Voice (beside the
  Transcription and Speech pickers it depends on; not General, which holds app-wide behaviour). The section footer adds
  "Highlight each word times words for voices that don't report them, by transcribing the spoken audio on this Mac."
  **Which model measures:** the chosen Transcription model when it runs on this Mac, else any downloaded on-device speech
  model, else none: the row stays, off and disabled, with "Needs an on-device transcription model". A cloud
  transcriber never measures, so the switch never sends audio off the Mac. Stored as `readAloudWordTimings` (bool), beside `readAloudEngine` and `readAloudVoice`. On, local and cloud chunks are measured: the chunk's audio, made once, is transcribed on-device
  and its timed words are matched to the chunk's text, giving `Word` marks (`Measured`). Speech is never made twice.
  If no on-device transcription model is ready, it stays on sentences and the switch's row says why. System voices
  are unaffected (already words).
- **One player:** `playback` plays every engine's chunks and sends `Event::SpeechMarkStarted { request_id, chunk,
  range, unit }` at each mark's start, beside the chunk events; stop works the same for every engine.
- **One render:** Save audio and `generate_audio` keep the marks with the file (`AudioFacts.marks`), so a saved reply
  follows along in Gallery the same way.
- **Swift presents:** the Read Aloud button (speaker → spinner → stop, P569) and the highlight of the current mark in the
  reply (P570; its range comes from Rust, so there is no text search as the old app needed); Gallery's player from the
  saved marks; the switch row. Highlight style is a design call, specified with a mock before it is built.

## Phase 2 milestones
- [x] 2.1 Rust: `SpokenChunk` and the three engines on it (system voices rendered with markers); sentence chunks
- [x] 2.2 Rust: the "Highlight each word" setting and its measuring step (on-device transcription, matched to the text)
- [x] 2.3 Rust: one player for every engine, mark events; saved marks in `AudioFacts`
- [x] 2.4 Spec and mock: the Read Aloud button, the highlight (chat, Gallery), the switch row; approval
- [x] 2.5 Swift: button and highlight from the events and saved timings
- [ ] 2.6 Audit; the user builds

## Risks
- AVFAudio hands rendered buffers to the main queue: rendering system voices needs the app's run loop (the existing
  render test is ignored for this), and one forum report says the buffer callback stops on macOS 26.4.1. If it fails,
  system voices fall back to the delegate's word ranges while AVFAudio plays, keeping the same events.
- Measuring (switch on) costs one local transcription per chunk; it runs while the previous chunk plays, as synthesis
  already does.
- Per-sentence cloud requests are more, smaller calls; usage is billed by characters or audio, so the cost is the same.

# Spec audit (2026-12-10): decisions folded in
Phase 1
- One table (`registry/capabilities.rs` `CORRECTIONS`) names every correctable capability, its stored key and reader;
  the profile, the ⋯ menu and saving (`core/settings/providers.rs` `SetModelOverride { capability }`) read it. Stored
  keys: `textOutput`, `imageOutput`, `audioOutput` (serde renames). `audio`, `vision`, `pdf` keep meaning input: no
  rewrite of saved models; a user re-declares output with Gives › Audio.
- `ModelProfile` gains `corrected_outputs`; `known` counts it. Guessed: an item is guessed when its fact's source is a
  guess and the user didn't set that modality. A model no source describes shows no Takes or Gives; Can items a source
  states still show.
- Shown only, never corrected: Takes Text and Video, Gives Vector (a correction is refused, `InvalidInput`).
- Every list gets Rust's capabilities: `api::ProviderModel { capabilities, corrections }` from `make_models` (saved and
  offered models, cloud and server providers' rows); `ModelChoice.capabilities` beside `profile` (kept: the chat
  picker reads `profile.reasoning`); `SpeechModelOption.capabilities` (on-device, Apple and Hex: Audio → Text; providers'
  from their profile); on-device catalog choices from their kind (Voice: Text → Audio; Chat: Text, + Image when it
  sees → Text, Tools when it calls tools).
- The ⋯ menu's toggles come from Rust with their current value (`CapabilityToggle { capability, on }`); Swift saves
  the opposite and decides nothing.
- Kit `CapabilityIcons` takes plain groups (symbol, title, guessed); `CapabilityWords` (Features/Shared) names and
  symbols the capabilities. The line reads groups with commas and separates groups and marks with " · ":
  "Text, Image → Text · Tools, Thinking · Live". The line says "Tools"; the menu and VoiceOver say "Tool calling".
- FFI capability types go in a new `ffi/src/types/capabilities.rs` (with `Modality`, `ModelOverrides`,
  `ModelProfile`); usage types move to `ffi/src/types/usage.rs`, so `types/models.rs` falls under 1,000 lines.

Phase 2
- Chunks: one sentence each; sentences under 60 characters pack with the next; one over 600 is cut at a space.
  `CLOUD_CHUNK_CHARS` and `chunk_chars()` go; the tests that read them change.
- Marks: `SpeechMark { text, offset, at_ms, unit, source }`: `offset` is a word's place in its sentence (Rust's); Swift finds the sentence's text in the one block that holds it and underlines the word at that offset. Speakable text keeps one line per block line, and packing never crosses a line. Swift finds `text` in the rendered reply by searching on from the last match, as the old app did
  (the reply is rendered Markdown, the speakable text isn't); Rust owns timing, Swift owns where it sits on screen.
- `SpeechChunkStarted` stays (audio began; clears "preparing"). `SpeechMarkStarted { request_id, chunk, mark }` carries
  every highlight, sentence marks included.
- One timeline: `speech/marks.rs` places each chunk's marks on one clock (chunk start + mark), used by the player and
  by the saved file. The player's cpal callback counts frames played (at the device rate) and sends each mark as it
  passes; no timers.
- System voices render with the marker callback (`writeUtterance:toBufferCallback:toMarkerCallback:`); UTF-16
  `textRange` maps to chars; `byteSampleOffset` over the buffer's bytes per frame and rate gives the time. No fallback
  path: if rendering fails, speaking and saving fail with its error, as saving does today.
- Measuring (`speech/measure.rs`): api picks the model (chosen transcription on this Mac when it returns timed words,
  else a downloaded on-device model that does; Hex and Apple never, they return no word times) and passes a measurer
  to `speak_reply` and `render_speech`. Words matched in order to the chunk's text; unmatched words take their
  neighbours' times. No timed words: sentence marks stay. The first chunk waits for measuring (accepted).
- Setting: `SettingKey::ReadAloudWordTimings`, `DefaultModelsChange::SetReadAloudWordTimings`, read with Read Aloud;
  Rust sends the switch's state as `WordTimings { on, available }` (built: `available` a bool; the row's reason is the one case it can be false); Swift words it.
- Saved marks: `RenderedSpeech.marks`, `AudioFacts.marks` (`#[serde(default)]`, ms from the file's start, ADR 0015);
  Gallery reads them in 2.5.
- Already built (P569): `ReplyActionBar` Read Aloud button, `ChatViewModel` speaking state and `.speechChunkStarted`.
  2.5 adds the highlight from `SpeechMarkStarted` once its style is approved (2.4).
- Risks added: per-sentence cloud requests write one usage row each and meet providers' request-rate limits sooner.
