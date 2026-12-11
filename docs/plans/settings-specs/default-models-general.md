# Spec: Settings › Default Models and General (from the old app)

Legacy root `legacy/web/src/features/settings/components/` (DefaultModelsPanel, ProviderDefaultsSection, DefaultsList,
ReadAloudVoiceRow, GeneralPanel, shared/CapabilityRow, shared/ModelSelect); hooks `features/settings/hooks/`
(useProviderDefaultRows, useProviderDefaults, useSpeechModels, useLocalModels); copy in `config/defaultModels.config.ts`,
`settingsCopy.config.ts` (`GENERAL_COPY`), `providerDefaults.config.ts`, `readAloud.config.ts`,
`imageGeneration.config.ts`, `transcription.config.ts`, `modelMenu.config.ts`, `onboarding.config.ts`,
`audio.config.ts`, `kitCopy.config.ts`. Paths below are relative to `legacy/web/src/`. "Mac" = what the old app showed
on macOS (`platform/index.ts`: `hasLocalModels`, `canRecord`, `canCaptureSystemAudio` true; `hasHaptics` false).

Out of scope or changed per `docs/plans/settings-rebuild.md`: Deepgram and ElevenLabs models are not offered anywhere
(D3); Haptics is hidden on the Mac (D8); Theme stays a per-Mac preference, not a setting (D4); cloud speech-to-text
models are not offered (ADR 0016; the Rust port of the default sets already has no cloud transcription,
`crates/core/src/models/registry/defaults.rs:72-73`).

# Default Models

Pane header (`SettingsNav.tsx:44`): title "Default Models", description "The model Roci uses for each job: chat,
transcription, summaries, speech and images." Group AI.

## Model picker (every job row, `shared/ModelSelect.tsx`)
- Row: job tile, job title, picker on the trailing side (`shared/CapabilityRow.tsx:12-14`). Picker label "Model"; the
  chosen model's icon leads it.
- Menu (Mac: the native model menu, `shared/components/modelMenu.ts:55-77`): an Off row first where the job has one;
  then a header per provider (provider title) with its ready models; then "Needs setup" with models that can't run yet
  (`modelMenu.config.ts:4`). Each row: icon, name, grey facts line, check on the chosen one.
- Facts line (`modelMenu.ts:22-39`, `modelMenu.config.ts:6-13`): ready models show their capabilities as
  `CapabilityWords.line` ("Text, Image → Audio · Tools, Thinking", from Rust's `ShownCapabilities`), then marks (speech models that stream: "Live", `transcription.config.ts:28`),
  joined by " · "; a model that needs a step says "Download · {size}", "Downloading…" / "Downloading {n}%", or "Allow
  access"; a model that can't run says its hint (e.g. "Add OpenAI API key", `shared/utils/modelResolver.ts:209`).
- Choosing a model that needs a step runs the step (download, allow) and keeps the current choice until it is ready
  (`ModelSelect.tsx:40-48`). Rows that can't run and have no step are disabled.
- No value chosen: placeholder "None". No choices at all: the text "None" in place of the picker (`ModelSelect.tsx:26,
  57-59`).

## Layout (owner, 2026-12-11)
In order, each group hidden when it has no rows:
1. **Pick your own**: one row (glyph, "Choose each job’s model", the chat model's name) opening its own page with the
   job sections (Conversation, Titles & follow-ups, Speech, Images, Meetings, Search).
2. **Cloud**: each saved provider that is on and in the defaults table (`get_provider_defaults`); one without a key says
   "Add API key". Footer "Your own API key, paid to the provider per use."
3. **Local**: a standard server set up here and running now: llama.cpp (llama-server), Ollama, LM Studio
   (`DEFAULT_SET_SERVER_APPS`), named by its app, never by its address or port; any other server is picked under Pick
   your own. Footer "A server running on this Mac: llama.cpp, Ollama or LM Studio."
4. **On Device**: this Mac's Western and Indian language sets, and Apple Intelligence when it's available. Footer
   "Private and offline. Models download once."
- Row: logo, title, the jobs it covers (Chat · Transcription · Read aloud · Images), "In Use" on the set the settings
  hold now; opens the set's page, which loads with the kit's first-load (S3).

### A set's page (`ProviderDefaultsSection.tsx:22-39`, `DefaultsList.tsx:42-57`)
- Title: the row's title.
- Section "Defaults" (`onboarding.config.ts:121`), read-only rows: "Chat", "Summaries" (the chat model), "Transcription",
  "Speech", "Image generation", each with the model's name, or "Not set up" (chat, summaries, transcription), "macOS
  voices" (speech), "Off" (images) when the set has none (`onboarding.config.ts:125-127`). Footer "Change any one later
  under Pick your own."; when the set has no chat model "No default available: no chat model Roci can start with was
  found." (`onboarding.config.ts:124`).
- Model name (`DefaultsList.tsx:22-34`): this device's catalog name, "Apple Speech", "Apple Intelligence", the models.dev
  name, the saved display name, else the id.
- Action row, accent: "Use {title} Defaults"; "Download and Use" for this device's sets while any of their models is
  not installed; "In Use" (not accent, disabled) once in use. Disabled while busy (spinner) or when the set has no chat
  model. Footer "The models download in the background." while it downloads and isn't in use.

### What a set holds (`providerDefaults.config.ts:15-36`)
| Set | chat | transcription | readAloud | images |
|---|---|---|---|---|
| western (this device) | `gemma-4-e2b` | `whisper-small` | | |
| indic (this device) | `gemma-4-e4b` | `indic-transcribe-flex` | | |
| openai | `gpt-6-luna` | `gpt-4o-mini-transcribe` | `gpt-4o-mini-tts` | |
| anthropic | `claude-haiku-5-5` | | | |
| gemini | `gemini-3.1-flash-lite` | `gemini-3.1-flash-lite` | `gemini-2.5-flash-preview-tts` | `gemini-3.1-flash-lite-image` |
| openrouter | `openai/gpt-6-luna` | | | |
| mistral | `mistral-small-latest` | | | |
| groq | `openai/gpt-oss-20b` | `whisper-large-v3-turbo` | | |
| apple-intelligence | its model | | | |

A local server's set is its first saved chat model and first speech-only model (`services/ai/models/defaults.ts:33-39`).
A set offers only models the provider lists; when it has no transcription model, Apple Speech stands in where the Mac
has it (`defaults.ts:43-53`). The page shows the set judged on the set's own ids (a server: its saved models,
`defaults.ts:56-60`). Rebuild: the cloud transcription entries are dropped (ADR 0016).

### Using a set (`useProviderDefaultRows.ts:110-146`, `useProviderDefaults.ts:45-81`, `defaults.ts:62-106`)
1. Ignored while in use or while another set is busy.
2. Lists the provider's models now (fresh). Unreachable: "Couldn’t reach {name}. Nothing was changed." The chat model
   no longer listed: "{name} doesn’t list its default chat model. Nothing was changed." (`defaultModels.config.ts:39-40`;
   shown as toasts in the old app.)
3. Saves the provider on (`active`), adding the set's models it lacks (`{id, name: id, reported}`); a chat model chosen
   for transcription that isn't speech-only gets `overrides.audio = true`.
4. Writes, together: `chatModel` and `analyzeModel` = the chat model key (`provider::model`); `readAloudEngine` = the
   read-aloud model key, else `macos`; `readAloudVoice` removed; `imageProvider` + `imageModel` (removed when none);
   `transcriptionProvider` + `transcriptionModel` unless Apple Speech; `appleIntelligenceIntegration: {enabled: true}`
   when the chat model is Apple Intelligence.
5. Starts downloads of this device's set models not yet installed.
6. Apple Speech as transcription: asks Speech Recognition access if undecided, downloads its model, and only when it
   can run writes the speech pair plus `appleIntelligenceIntegration: {enabled: true}`; a denial keeps the previous
   speech model (`useProviderDefaults.ts:62-70`, `defaults.ts:73-77`).
- In use = every key step 4 writes (speech included) equals the stored value, ignoring `appleIntelligenceIntegration`
  and `readAloudVoice`; a set with no chat model is never in use (`defaults.ts:63-70`).

## Section "Conversation" (`DefaultModelsPanel.tsx:178-182`)
Footer "The model new chats start with." Row "Chat": chat models of active providers (their saved models that take
and give text), plus Apple Intelligence while `appleIntelligenceIntegration` is on, plus installed chat models on this
device (`shared/utils/modelResolver.ts:132-141`, `services/ai/models/records.ts:57-66`). Writes `chatModel` (model key).
Default: none ("None").

## Section "Titles & follow-ups" (`DefaultModelsPanel.tsx:114-132`)
Footer "Once a reply is done, the chat’s own model names a new chat and suggests follow-ups." Switch rows "Name chats
automatically" → `chatTitles`, "Suggest follow-ups" → `followUps`; both default on (absent = on).

## Section "Speech" (`DefaultModelsPanel.tsx:186-202`)
Footer (Mac) "Speech-to-text for transcripts, imports and dictation. Read aloud speaks replies; play a sample to hear a
voice." (`defaultModels.config.ts:17-18`).
- **"Transcription"** picker (`DefaultModelsPanel.tsx:36-56`, `services/ai/transcription/catalog.ts:86-94`), in order:
  "Apple Speech" (only while `appleIntelligenceIntegration` is on; marked "Live"; steps "Allow Speech Recognition" /
  "Download the speech model for your spoken language", hint "Not available on this Mac",
  `services/ai/transcription/appleSpeech.ts:27-37`); this device's speech models (not installed: size and Download
  step; "Live" when they stream); Hex models while `hexIntegration` is on (none: row "Hex" with "Open Hex" / "Download
  a model in Hex"); providers' speech models (rebuild: none, ADR 0016; Deepgram/ElevenLabs out, D3). Writes
  `transcriptionProvider` + `transcriptionModel` together. Rebuild: choosing Apple Speech also writes
  `appleIntelligenceIntegration: {enabled: true}` (`make_speech_settings`, as `defaults.ts:73-77`).
- **"Speech"** (read aloud engine) picker (`DefaultModelsPanel.tsx:59-80`): "macOS voices" with "Built in" (value
  `macos`, default, `readAloud.config.ts:8-10`); this device's voice models (size; Download step until installed);
  cloud voice models the user added on OpenAI and Gemini (`readAloud.config.ts:18-21`; ready once the provider has a
  key). Writes `readAloudEngine` and removes `readAloudVoice`.
- **"Voice"** row (`ReadAloudVoiceRow.tsx:25-64`): a Play button then a picker "Voice".
  - Voices: the engine's own (system and voice-model voices from the backend, re-read when the window regains focus,
    so voices added in System Settings › Spoken Content appear); a cloud engine's fixed list, default first: OpenAI
    `alloy, ash, ballad, coral, echo, fable, nova, onyx, sage, shimmer`; Gemini `Kore, Puck, Charon, Fenrir, Aoede,
    Leda, Orus, Zephyr`. Option text "{name} · {detail}" or "{name}".
  - Shows `readAloudVoice`, else the first voice. Choosing the first voice removes `readAloudVoice` (null = engine
    default); any other writes its id.
  - Play button: label "Play a sample" when idle, "Stop the sample" while preparing (spinner) or speaking (■); disabled
    until the engine is ready (voice model downloaded). Speaks "Hi! This is how your replies will sound when Roci reads
    them aloud." (`readAloud.config.ts:12`) with the chosen engine and voice, as Read aloud does; pressing again stops.
    Rebuild: `speak_sample(engine, voice)`.

## Section "Images" (`DefaultModelsPanel.tsx:85-111,204-206`)
Footer "Used when you ask chat for an image." Row "Image generation": "Off" first (`imageGeneration.config.ts:39`),
then image models the user added on OpenAI and Gemini (ready once the provider has a key). Writes `imageProvider` +
`imageModel`; Off removes both. Shown as Off unless both are set. Default Off.

## Section "Meetings" (`DefaultModelsPanel.tsx:208-217`)
Footer (Mac) "Writes each meeting’s overview, decisions and action items. Meeting search finds meetings and chats by
meaning, on this device." (`defaultModels.config.ts:20-21`).
- **"Summaries"**: the chat choices. Shows `analyzeModel`, else `chatModel`. Writes `analyzeModel`.
- **"Search"** (`DefaultModelsPanel.tsx:135-144`): this device's embedding model; hidden when the catalog has none.
  Installed: its name (muted text). Else the download control (`shared/components/ModelDownloadButton.tsx:34-63`):
  "Download"; while downloading "■ {n}%" ("Preparing…" before a percent), pressing it cancels ("Cancel download",
  `kitCopy.config.ts:20-21,53`). No setting is written.

# General

Pane header (`SettingsNav.tsx:49`): title "General", description "How Roci records, imports and looks." Group App.
Copy `config/settingsCopy.config.ts:4-37`.

## Section "Appearance" (`GeneralPanel.tsx:60-89`)
Footer "Tool Activity shows the tools used in each answer. Model icons load from huggingface.co."
- **"Theme"**: segmented "Light" / "Dark" / "System" (sun, moon, monitor icons); default "System". Stored per device
  (`localStorage`, `shared/contexts/ThemeContext.tsx:38-52`), not in settings. Rebuild: per-Mac `UserDefaults` (D4).
- **"Model Icons"**: switch (a11y "Show model icons") → `showModelAvatars`; default off. Loads org avatars from
  huggingface.co for servers' models.
- **"Tool Activity"**: switch (a11y "Show tool activity"), on = `hideToolCalls` false; default on.

## Section "Haptics" (iPhone and iPad only; hidden on the Mac, D8)
Footer "A light tap when dictated words land, a choice changes or something fails. Turning off System Haptics in
Settings › Sounds & Haptics also silences them." Switch "Haptics" → `haptics`, default on (`GeneralPanel.tsx:91-98`).

## Section "Imports" (`GeneralPanel.tsx:100-115`)
Footer "How many imported audio files Roci processes at the same time." Row "Audio Processing", menu "One at a time",
"2 at once", "3 at once", "4 at once", "5 at once". Writes `jobProcessing`: One at a time → `{mode: "sequential",
maxConcurrent: 2}`; n → `{mode: "parallel", maxConcurrent: n}`. Reads parallel as `maxConcurrent` (2 when absent),
anything else as One at a time. Default `{mode: "sequential", maxConcurrent: 2}`; limit 5 (`audio.config.ts:61-64`,
`shared/contexts/SettingsContext.tsx:54`). Rebuild: the import queue honours it (D2).

## Section "Capture" (Mac, `GeneralPanel.tsx:117-134`)
Row "Input Source", menu "System + Microphone" / "System Audio" / "Microphone" → `defaultAudioSource`
(`systemAndMicrophone` / `system` / `microphone`); default `systemAndMicrophone`. Footer = the chosen source's need:
"Screen Recording and Microphone access required." / "Screen Recording permission required." / "Microphone access
required." (`audio.config.ts:19-33`).

## Section "Transcription" (`GeneralPanel.tsx:136-156`)
Row "Transcribe", menu "While Recording" / "After Recording" / "Only When I Ask". One choice writing two keys
(`GeneralPanel.tsx:27-31`): While → `liveTranscription: true, autoTranscribe: true`; After → `false, true`; Only When I
Ask → `false, false`. Read: `liveTranscription` → While; else `autoTranscribe` → After; else Only When I Ask. Default
Only When I Ask (`autoTranscribe: false`, `SettingsContext.tsx:53`).
Footer per choice:
- While: "The transcript and notes build as you talk; Stop finishes them and writes the summary." then the live line
  for the chosen speech model (`useSpeechModels.ts:79-87`, `transcription.config.ts:24-27`): "With your speech model,
  words appear as you speak." (streams for every side of the capture source) / "With your speech model, words appear
  as you speak in dictation, and every few seconds in meetings." (streams one side only) / "With your speech model,
  words appear as you speak if it streams, otherwise every few seconds." (cloud model, tried) / "With your speech
  model, words appear every few seconds." (no streaming engine); nothing when no speech model is chosen.
- After: "Stop transcribes the recording and writes the summary."
- Only When I Ask: "Recordings are kept; transcribe one from its page when you want it."

# Confirmations
None on either pane. Deleting a downloaded model (not offered here) confirms in Providers › On this device.

# Settings keys written
| Key | Written by |
|---|---|
| `chatModel` | Chat; a set |
| `analyzeModel` | Summaries; a set |
| `transcriptionProvider` + `transcriptionModel` | Transcription; a set |
| `appleIntelligenceIntegration` | a set with Apple Intelligence chat or Apple Speech; Apple Speech chosen (rebuild) |
| `readAloudEngine`, `readAloudVoice` | Speech, Voice; a set |
| `imageProvider` + `imageModel` | Image generation; a set |
| `chatTitles`, `followUps` | Titles & follow-ups |
| `showModelAvatars`, `hideToolCalls` | Appearance |
| `jobProcessing` | Imports |
| `defaultAudioSource` | Capture |
| `liveTranscription` + `autoTranscribe` | Transcription |
| `haptics` | (iOS only) |
| provider row (`active`, saved models, `overrides.audio`) | a set |
