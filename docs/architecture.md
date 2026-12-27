# Architecture

How Roci is put together: a Rust backend and a native Mac app. The rules (names, layout, dependency direction) are in
`docs/conventions.md`; the decisions behind this page are in `docs/adr/`; where each old file went is in
`docs/migration.md`.

## The layers

```
macos ─┬─► Features ─► Client
       └─► BackendClients ─► ffi ─┐
                                  ├─► api ─► ai ─► core
                            cli ──┘
```

| Crate | Package | What it is |
|---|---|---|
| `crates/core` | `roci-core` | Everything kept and run on-device: the database, search, knowledge, meetings, recording, transcription, read aloud, local models, settings, secrets, integrations. Knows nothing about LLM providers or a UI. |
| `crates/ai` | `roci-ai` | The LLM layer on Rig 0.47.2 (ADR 0013): providers, the agent loop, tools, MCP, structured output, prompts. |
| `crates/api` | `roci-api` | `Backend`, the one API the apps call: it starts everything, exposes async `verb_noun` methods by domain, `capabilities()`, `subscribe_events()` and `stream_chat()`. Every error is `ApiError { code, message }`. |
| `crates/ffi` | `roci-ffi` | UniFFI exports of `api` for Swift (ADR 0017). No logic. `pairing` lets paired devices in: `PairingHost` listens, makes the QR code's link and answers a device's calls with this same `Backend`. In Swift, `LocalClient`'s `PairingDesk` keeps it open while a device is paired or a code is on screen (Settings › iPhone), and the Mac's `ComputerNetwork` (the `PairingNetwork` trait) says where it is found: its Wi-Fi or Ethernet address, its `.local` name, then Tailscale. Rust asks it for each QR code and each time a device connects (`get_reach`); a connected device asks again when this Mac's networks change (`report_reach_changed`). `PhoneWakeHold` (`macos/Platform/Power`) keeps the Mac from sleeping on its own while Keep this Mac awake is on, an iPhone is paired and the Mac is plugged in. |
| `crates/wire` | `roci-wire` | The types that cross to an app, in this process or from a paired computer, and `with_calls!`, the one table of what a paired device may ask: both ends are made from it. The `host` feature adds the conversions from core, ai and api. |
| `crates/remote` | `roci-remote` | A paired device's side for the phone apps, exported by UniFFI: `pair_device`, and `Remote`, whose calls the computer answers. `saved` keeps a copy of the 50 latest chats' rows, the latest messages of 20 of them and 100 dictations, one file each in the folder the app gives; it answers those calls while the computer can't, and is erased once the computer has removed the device. `Remote::leave` ends a computer's turn before another's (ADR 0049). `DeviceSpeech` is the device's own dictating, over core (ADR 0046), and `delivery` sends each of its dictations once, to the computer it was said for. `conversation` and `computer_speech` are the device's end of talking and dictating through the computer (ADR 0048). |
| `crates/link` | `roci-link` | A paired device's connection (ADR 0044): each side's key, the one-use pairing code, frames over TLS 1.3, `Host` for the computer and `Client` for the device. The client knows which address it is connected at, and can try another beside it, which is how the iPhone proves that it works away from home (`Remote::check_away`). Knows nothing of chats or settings. |
| `crates/cli` | `roci-cli` | Developer CLI over `api`: `chat`, `search`, `meetings list`, `dictate`, `eval`, `retrieval`. |

A crate only calls the one below it. `cli` and `ffi` reach core's types through `roci_api::types`.

## The Mac app

| Where | What it is |
|---|---|
| `app/Sources/UI` | Theme tokens and shared components. Imports nothing else from this repo. |
| `app/Sources/Typing` | How the iPhone's keyboard reads taps and swipes as words: `WordTyping` over `TapReader`, `SwipeReader` and `WordList` (`English.words`, read in place), and `LiveTyping` for a dictation's words. Pure Swift; only `ios/Keyboard` uses it. |
| `app/Sources/Client` | The `BackendClient` protocol views use, the domain models, and the platform protocols; `Mock/` is sample data. Builds for macOS and iOS. |
| `app/Sources/BackendClients` | `BackendClient` over the bindings. `Local/` is `LocalClient`, the backend in this process, and what starts it (Mac only); `Remote/` is `RemoteClient`, the paired computer's backend (iPhone only); `Callbacks/` is Apple's speech model and the conversation's audio engine as the backend calls them, for both; `Mapping/` turns the wire's types into `Client`'s. `ClientNames` makes a bare name `Client`'s where Bindings has the same one. |
| `app/Sources/Features` | One folder per screen or feature: views and their view models. `Artifacts/` holds `ArtifactViewModel`, the one holder of a chat's artifacts (the reply's cards, the side pane and the full page read from it), and `ArtifactPane`, the one view of an artifact, which the pane and `ArtifactPage` both show. |
| `app/Sources/Bindings`, `FFI` | Generated from `crates/ffi` (Mac) and `crates/remote` (iPhone), with `WireBindings` shared. Never edited; only `BackendClients` imports them. |
| `macos/App` | The app itself: windows, menus, the menu bar, global shortcuts, the dictation panel, updates (Sparkle). |
| `macos/Platform` | Apple frameworks behind `Client`'s protocols: Apple Intelligence and Speech, the voice conversation's audio engine, Calendar and Reminders, Notes, Spotlight, notifications, PDF text, the network, power, and typing a dictation into other apps. |

`ios/App` is the paired iPhone app (ADR 0030, 0044). It can be paired with several Macs, one open at a time (ADR 0049).
`PhoneSession` opens, switches, adds and removes them, one change at a time, and holds the open one's `RemoteClient`.
`PairingStore` keeps each in a Keychain item of its own, with where it can be reached as of the last connection;
`ComputerFolders` is the one place that knows each Mac's folders. `ComputersViewModel` tells the screens which Macs there are. Its screens are in `Features/Phone`, over the shared chat and dictations.

`AIConsent` (`Features/Phone`) holds whether what is asked and said on the iPhone may go to the AI companies the Mac uses. The
Mac says which they are: `ModelChoiceGroup.kind`, from core's `get_provider_kind`, is `Cloud`; an older Mac leaves it out, and the question
then names none. Its answers are kept in `UserDefaults` under the Mac's public key and dropped when that Mac is removed. Sending, talking
and dictating into a chat ask `maySend` first; a dictation of the app's own is written by the iPhone until it is allowed.
The welcome page's sample is `MockClient.demo()` behind the same `PhoneViewModel`: no pairing, no network, no consent.

Talking and dictating in the iPhone app go through the Mac (ADR 0048). The chat's `VoiceViewModel`, `ConversationStage` and
composer are the Mac's own; `RemoteClient` starts both, with `VoiceProcessingAudio` as the conversation's ears and voice.
On the Mac, `DeviceAudio` and `device_dictation` (`crates/api`) take the sound that `ffi::pairing` hands them from the call.
Whenever the Mac can't write, the iPhone's own model does, and `DictationTakenOver` says so.

Kept files stay on the Mac. A view that shows one awaits `bringFile` (the `\.bringFile` environment value, `BackendClient.bringFile`):
`RemoteClient` copies the file to the iPhone's caches once, and the Mac's client has nothing to do. An artifact's page gets its
stylesheet and scripts over the same connection (`fetch_runtime_file`).

Dictating on the iPhone (ADR 0046) works paired or not. `PhoneSpeechViewModel` (`Features/Phone/Speech`) is the one owner of a
dictation there, whoever asked for it: the app, the keyboard or iOS's own buttons. It uses three protocols and types of
`Client/PhoneSpeech`: `PhoneSpeech` (`DevicePhoneSpeech`, over `crates/remote`), `PhoneSpeechSystem` (`ios/App/SpeechSystem`:
the permission, time to finish, the Live Activity) and `KeyboardLink`, the App Group the app and `ios/Keyboard` talk through.
While the keyboard's dictation runs, the app leaves it what is heard so far, erased when the dictation is over, and the
voice's three levels as one number on a system notification (`VoiceMeter`, 20 a second at most, nothing on disk).
In the keyboard, `KeyboardWriter` is the one that changes the text being written: keys, corrections, swipes and dictated words.
`WrittenText` (`Typing`) keeps what was just written, for apps that tell a keyboard late or never. The keys come first; the
iPhone's dictionary, Apple's model and the microphone's page load after them, and the page goes when memory is short.
With Apple Speech chosen the keyboard dictates by itself (ADR 0047): `KeyboardMicrophone` hears, `KeyboardDictation` writes.
With one of Roci's own models chosen it asks the app. In the app, Apple Speech is `AppleModel` (`crates/remote`) over the Mac's
own `AnalyzerSpeechRecognizer`, handed in as the `AppleSpeech` callback `crates/wire` exports to both apps.
`ios/Widgets` draws the Live Activity and the Control Center button; `ios/Shared` holds the intents both it and the app need.

## core

| Module | Holds |
|---|---|
| `store` | One SQLite writer and a pool of `query_only` readers (WAL; sqlite-vec and GraphQLite on every connection), the schema and its upgrades, retention purges, storage usage. Writes run through `Store::write_*`, reads through `Store::read_*`. |
| `events` | The one `Event` enum (past tense) on a tokio broadcast channel. |
| `secrets` | API keys AES-256-GCM-sealed in their provider rows under one Keychain item. |
| `settings` | Key-value settings and provider rows. `read_provider_status` is the one rule for a provider's state, cloud or server: set up, switched on, last check. |
| `sessions` | Chats, and the sidebar list of meetings and chats. |
| `meetings` | Meetings, transcripts, summaries, notes, categories, to-dos, reminders, pipeline steps, call links, reminder timing, call detection. |
| `knowledge`, `memories` | The knowledge graph and memories, as Cypher on GraphQLite. An entity in the graph is in People; only an invitation, the user or an approved suggestion makes one (ADR 0042). `knowledge::heard` keeps the names each meeting heard, in SQL, and `link_meeting` alone turns them into links; `link_name`, `unlink_entity`, `remove_entity` and `meetings::attach_event` are the user's changes. `knowledge::briefs` gives a summary or a chat the one-line cards of who it is about. `knowledge::cards` reads the People tab's cards in one pass (last meeting, the one thing to say, open and late to-dos). `knowledge::profiles` owns the card of a person, organization or project, and the user's own: Edit and roci_people save through `save_entity`, and what the user wrote wins over what meetings say. `knowledge::user` guesses which person the user is, from the guest their calendar marks as them and then the Mac's account name; it only asks, and `set_self` keeps the answer. `knowledge::overview` reads the Agenda's lists in one pass: late and due-today to-dos that are the user's, meetings whose steps failed, others' open to-dos grouped by person, the week's most discussed. `api`'s `get_overview` takes today and the week on this Mac's clock (`read_local_days`), keeps the calendar's meetings (`is_meeting`, as reminders do), and splits them into Next Up (with its people's briefs), Later Today and This Week; the app only lays them out. |
| `skills` | Documents that say how to do a job (ADR 0037): the app's own, rewritten at launch, and the user's; the rules for saving one, and `skills::document`, which reads and writes `SKILL.md`. |
| `routines` | What the app does by itself (ADR 0038): each routine's request, skill (optional), trigger, tools and next time, `routines::triggers` (when each is due, missed times), and `routines::runs` (the queue, the history, how a run ended). Its limits are in `settings::routines`. |
| `fetched` | What a service lists, kept as a file with when it was fetched and old after a day: models.dev's facts and companies' voices. |
| `library` | Kept files (`assets/`), and the `DocumentReader` trait for PDF text. `library::artifacts` is the one place an artifact (a web page a chat made) is written: its file is the page, a change keeps the page it replaces in `artifact_versions` and then swaps the new one in, and `artifacts::runtime` is the one list of bundled files a page may load (three libraries and the app's stylesheet), and frames a page written as a body with the app's head (`frame_page`); `ArtifactPage` carries both, `content` as written and `shown` as it runs. The Gallery (`library::gallery`) lists images, audio and artifacts, artifacts by tag too. |
| `search` | Hybrid search (FTS5 BM25 and sqlite-vec KNN fused by RRF, k = 60), ⌘K session search, finding by name (`names`: one order for everything "@" offers), per-source index state, and the indexer: a tokio task that follows saves through events, splits sources into pieces and embeds them through the `Embedder` trait. At launch it indexes what changed since, failed, or waits for the model. |
| `models` | The curated catalog, model storage (own and Hugging Face cache layouts), downloads (HTTP Range resume, SHA-256 check before use, ADR 0008), the in-process llama.cpp engine and the bundled llama-server (ADR 0010), GPU turns, a voice conversation's hold on the models (`reservation`: every other model is refused, and indexing, meeting steps and routines wait until it is dropped), GGUF readings, the model registry and models.dev facts, AI usage and pricing. |
| `recording` | Microphone and system audio (Core Audio tap, ScreenCaptureKit fallback), tracks, mixdown, recovery, pause and echo, the wake lock, permission reads (ADR 0003). |
| `transcription` | transcribe.cpp models, Hex, Apple speech through the `AppleSpeech` trait, and a provider's model through the `CloudTranscriber` trait (ADR 0016), which also opens a live session (`CloudSession`) with a model whose profile has a `session_limit`; `cloud_live` ends its turns at pauses and moves a long stream to a new session. Silero VAD, vocabulary, and one pipeline for every engine: speech is cut by the model's traits (`SpeechTraits`, or a provider's `CloudProfile`), each part's words are checked (`output_check`: the vocabulary read back, a loop, far too few words, a script none of the spoken languages uses) and a faulty part is heard again (`parts`), with speaker labels after, live streams, live meeting transcription, dictations. Speaker turns (`turns`): one speaker's lines under 3 s apart join, never across a chapter's start, each turn knowing its chapter and where each of its lines sits and starts (the player marks the line being heard); the page, ⌘F and export read the same turns, and Copy Section is one chapter's lines (`ExportPart::Chapter`). |
| `speech` | Read aloud: system voices, on-device voice models, and a provider's model through the `CloudVoice` trait. Every voice goes through `speak_in`, which holds the time limit, and `ReadingVoice` holds the one backup rule: a system voice takes over from one that fails. `voice_list` holds the voices of each engine: a company's are kept in `cache/` and asked for again when a voice page opens and they are a day old, or a key is saved (ADR 0045). `speak_sentence` gives a listener one sentence as sound, `sentences` cuts a reply as it is written, and `DuplexAudio` is the trait its sound goes through (ADR 0043). |
| `conversation` | A voice conversation's rules, as one plain function over its state, and its hold on the microphone and the models (ADR 0043). `transcription::ears` finds and transcribes its speech. |
| `integrations` | Hex, and the `CalendarSource` and `Notifier` traits. |

## ai

| Module | Holds |
|---|---|
| `providers` | One file per provider: openai, anthropic, gemini, mistral, groq, xai (its speech; its chat is openai_compatible's), deepgram, assemblyai and elevenlabs (speech to text alone), ollama, openai_compatible, llama_server (on rig-core's clients), llama_local (a Rig model over core's in-process engine), apple_on_device (a Rig model over the `AppleOnDeviceModel` trait). Provider quirks travel as `CallSettings`. Beside them: `listing` (model lists: a test, a scan of the servers and Add Model ask the same way, key included), `media_client` (the one provider switch for media: Rig's `DynModel` per operation), `media` (image generation, tool files) and `audio` (cloud voices and transcription, ADR 0009). A provider's speech models fill two slots, each saying only what differs: `Transcriber` hears, `Speaker` speaks (its voices, its Rig model); `speaker::SpeechWire`, `transcriber::UploadWire` and `voice_list::VoiceListWire` are the Rig wires for a speech endpoint, an upload and a list of voices Rig has none for. `live` is every provider's live transcription: one `LiveSession` on Rig's WebSocket, told by a provider's `LiveProtocol` how its messages read. |
| `agent` | One chat turn as a rig-agent run. One hook does step_guard (tools off at the tool-call limit or on a repeated call) and context_fit (history trimmed to 70% of the window left after the instructions and tools) per turn through `RequestPatch`, narrows deferred tools (ADR 0014) and carries each provider's body fields. Citations and extras (title, follow-ups) follow the run. |
| `tools` | roci_knowledge (find and read), roci_todo, roci_memory, roci_people, roci_chart, roci_artifact, roci_image, roci_audio, roci_settings, roci_skill, roci_routine, apple_notes, apple_calendar, tool_search, named by one rule (ADR 0033); each calls core directly. Writes go through the `Approval` trait; `tools::held` keeps a call for the user instead of making it. |
| `mcp` | The client (stdio and Streamable HTTP, `list_changed` through rig-rmcp, tools with approval and cancel, deferred from ten on); the app's own server on a 0600 Unix socket serving the tool registry (ADR 0004); the relay; coding-agent registrations, which write only when asked, back up first and remove exactly their own entry. |
| `structured` | Schema-checked output with one shorter retry; the meeting analysis. |
| `prompts` | Every prompt text the model reads, one file per prompt. The app's name comes from the identity values. |

## Startup (`Backend::start`)

1. Create the event stream and subscribe the indexer's receiver, **before** the store opens, or it misses
   `StoreOpened` and launch indexing never runs.
2. Open the store: migrate, then put kept files in order (old folders moved in, inline attachments written out, strays
   swept).
3. Apply the saved model folder; start search; load models.dev's catalog in the background.
4. Build transcription, live meeting transcription, dictation, read aloud, the speech engines (on-device, Hex, Apple and
   the cloud, ADR 0016) and notifications.
5. Start meeting reminders, call detection (macOS, when a notifier is given; it gets its Notifications switch once it
   runs), to-do reminders (the saved ones queued with macOS afresh), the Apple Notes writer and MCP: connect the active
   servers and start the app's own server. Coding agents' configs are not touched.

6. Put back the runs the last quit cut off, and start the routines' worker.

`shutdown()` stops running meeting steps and chat replies, stops speech, frees in-process models (Metal's teardown
aborts otherwise), stops llama-server and MCP children, and finishes a running recording's tracks. It waits 3 s for a model still at work, since a run can't be stopped; then it answers false, and the Mac app
ends without the teardown (`AppDelegate.applicationWillTerminate`).

## A chat turn

`stream_chat` saves the question, picks the model (the chat's own, the chat model setting, or a GGUF file for
the CLI), builds the system prompt and the tool registry (built-ins, then connected MCP servers' tools, deferred
when there are many), and runs the agent. The reply's `ChatEvent`s are its one event path: `TextDelta`, `ReasoningDelta`,
`ToolCallPreparing` and `ToolCallPrepared` (a call the model is still writing, by key), `ToolCall` (a call started or
its result, as the saved part), `SourcesFound`, `ModelLoad` (a local model's load, live only), and `ApprovalNeeded` and `ApprovalWithdrawn` (a tool call waiting for the user). It ends with
`Finished` (then `Suggestions`), `Stopped` or `Failed`, each sent once the reply is saved. A provider that isn't on this
device and stays silent for 60 s fails the reply (`provider_silent`; paused while a tool runs). The saved reply keeps its
speed (`tokensPerSecond`: output tokens over the time the model spent streaming).

A reply can be followed live from any window or device. `ReplyStarted` says that a typed question's reply began; `join_reply`
gives what is written so far as events, then the rest as it comes. Both are read under the reply's one lock (`ReplyFeed`,
`crates/api`), so nothing is missed or repeated. Leaving never ends the reply; `stop_reply` does, from either. One that falls too
far behind is let go, and reads the reply once it is saved. A spoken reply or a routine's run shows elsewhere once saved.

A write a chat tool proposes is kept in its call's result (`ToolResultMeta.proposed`) with the user's decision: its card
in the reply and the model's history both read it there, and `answer_proposal` changes it there. MCP tool calls wait for
`answer_mcp_approval`. Over the app's own MCP server, writes commit at once (the agent asked the user).

A chat's model is the one picked for it (`chats.model`, schema v28), else its first reply's that didn't fail, else the
chat model setting. `Backend::get_chat` decides it, and `set_chat_model` takes only models of the same provider once the
chat has a reply.

`roci_settings` reads and updates (on a card the user approves) through `SettingsAccess`, which api's `settings_catalog` implements over the same
changes the Settings panes make: every value is checked when it is proposed and again when it is applied, and
`undo_proposal` puts it back. Keys in a pasted MCP configuration are held back before the question is saved
(`mcp::pasted`): the chat and the model see `{{NAME}}`, and the key goes from memory, or the card, into the server's
saved entry alone.

**References** ("@"): `api::references` lists everything a message can name (skills, tools, connected apps, meetings, people and projects, files,
chats) in one ranked answer, and on sending turns the picks into the model's words (`ai::prompts::attached`), the files to attach and the tools to
make ready. A message keeps them in one `data-references` part; the `data-meetings` parts of older messages are still read.
A finished meeting goes as its summary, notes and to-dos, and says its transcript is left out; the system prompt says how to
read it, as only that knows whether the reply has `roci_knowledge`.
People a question names without "@" go with it as one line each, at most three; a first name two people share adds no one.
A chat's page is read with what each reference is now: its sort, and whether it was deleted.

## A routine's run

`routines::worker` is one task: it queues what is due (`queue_due_schedules`, meetings coming up, a first summary), takes
the oldest queued run when nothing records, and sleeps until the next deadline or an event. `answer_run` waits for the
connected apps the routine needs, then `stream_run` asks the question as any chat does, with a `RunReply`: only the
granted tools, the ones set to Ask Me wrapped in `HeldTool`, the tool-call limit, and the day's cost. The reply's first
line gives the run's headline; none means nothing to report. What a run is told (`make_run_task`) is its skill
if it has one, the routine's request, the last result it builds on (`runs::find_last_result`) and what started it; search leaves it out. The run's end is saved, sent as `RunChanged`, and told in a
notification as the routine says (`notices::make_run_notice`), which opens the result.
A result is its chat (`Chat.run`): the chat list shows it only once the user replies. `list_routines` filters, sorts
by section and pages in `api::routines`, which gives each routine its one status and the section it sits in.

## A meeting

`start_recording` opens capture and a live-audio channel; live transcription turns the chunks into a draft
(`LiveTextUpdated`). A provider's refusal (`Error::is_lasting`) ends the chunks, and a model whose profile says it doesn't
go live gets none. Where a chunk has no words, the speech detector notes who spoke (`FinishedDraft::spoken`),
so the transcript made at Stop still has its speaker labels, with live text off too.
A run is told who and what it may hear: `SpeechJob::with_names` (`records::get_names`: `meetings.names`, else the calendar event's guests)
goes before the vocabulary in `vocabulary::list_terms`, and each engine takes the first ones it holds (`TermsUse`); a provider's
file writes them into its own request. `redo_meeting` saves the names and runs a finished meeting again with one run's `RunChoices` (model,
languages, a note on the summary); Settings stay, and a step that doesn't finish leaves the text it would have replaced. `meetings.redoing`
keeps that true over a quit. The version a redo
replaces is kept once in `meeting_versions` (`meetings::versions`), with the names it heard, and Restore Previous Version swaps the two. Correct Name
(`meetings::corrections`) respells one name in the title, transcript, summary, to-dos and the names it heard by the vocabulary's own rules, then links the meeting again; cards in People & Projects keep theirs. Its form opens from ⋯, or at a name right-clicked in the text (`textAction`, ADR 0039).
Who spoke when is saved at Stop in `meetings.spoken`, so labels don't depend on when the recording is transcribed.
On stop, a whole draft that passes the output check is the transcript; else `transcribe_meeting` runs the recording through the chosen speech model (on-device unless the user picked a cloud one) and saves the transcript;
then `ai::structured::analyze_meeting` writes the summary, to-dos and categories, saved by `meetings::save_summary`.
Each step is recorded so an interrupted meeting resumes.

## Events

Core sends `Event`s on one broadcast channel; `api` passes them to the app as `ApiEvent::Core` beside its own
(`CalendarChanged`, `MeetingRecordRequested`, `CallRecordRequested`, `RecordingCheck`, `HexSyncChanged`, `ActivityChanged`). A subscriber that falls more than 1,024 events behind
gets `ApiEvent::Lagged { missed }` and reads what it shows again.

The indexer is such a subscriber. When its receiver lags (`RecvError::Lagged`), it runs a reconcile pass at once:
every meeting, chat and document whose index state isn't ready, or that changed after it was last indexed
(`updated_at` / `last_message_at` / `created_at` newer than the state's `attempted_at`), is queued and indexed once saves
settle (`search::sources::list_stale_sources`). A missed save never waits for the next save or the next launch.

**From an answer to its passage:** a document search's citations keep each passage's words. When the chat reads a reply,
`chat_parts` turns them into `ReplySource::Document { passages }`, `search::pick_quote` choosing the sentences that answer
the search. A click opens `Destination.document(path, place)`; `ShellViewModel.open` hands the place to
`KnowledgeViewModel` and only turns a page when another one is open. The reader finds the quote in the text it shows
(`DocumentPlace.quoteRange`, spaces aside), so nothing depends on stored positions. A link inside the answer
(`search::passage`, ADR 0041) opens the same way, through `find_passage`. A scanned page has no words of its own to
find the quote in, so `read_page_words` reads that one page's picture again, by the same OCR the index uses, for its words
and where they are. Nothing of that is saved: the open PDF keeps the last page's words.

**Replacing a kept file:** `library::make_draft_path` names a draft beside the file, the draft is written, and one commit
renames it over the file and stores its new hash, so the file is the old one or the new one, never half of one. Text goes
through `save_file_text` and sends `FileAdded`. A marked-up PDF is written by PDFKit (`UI`'s `PDFMarkup`), checked by
opening it, and kept with `commit_markup`, which sends `FileMarked`: the indexer then reads only the PDF's notes and text
boxes, kept as pieces of their own after the document's. `PendingSave` (`Features/Shared`) is the one wait-then-save for
written notes and markup.

## The new chat page's suggestions

`api::start_page` picks them: `SOURCES` is the one ordered list of functions that each offer a `StartCard` from the Overview's
facts, and the first three win. It reads nothing while `hideStartCards` is on, watches nothing the user does, and calls no model.
`StartCardsModel` reads them while the page shows, again on a change or at `next_change_at`; `StartCopy` turns each into the
kit's `Offer`, and `ShellViewModel.take` does what its button says. The iPhone's new chat has none.

## Settings

Rust owns every setting's rules, defaults, catalogs and what it drives; the app sends one typed change at a time and
words what comes back.

- **Write:** `update_settings(store, |settings| -> Result<Vec<Patch>>)` builds the patches inside one write, so two
  quick edits both land and fields the app doesn't know survive. Each pane has a typed change enum (`GeneralChange`,
  `PersonalizationChange`, …); a refused change returns a typed problem and writes nothing.
- **React:** each write sends `Event::SettingChanged { key }`. Followers act on it: vocabulary is pushed to speech,
  Model Tuning resolves into the on-device engine, retention purges, MCP reconfigures, a notice kind mutes.
- **Read for pickers:** a model that can't run yet carries a typed `SetupStep` (an API key with its provider's name, a
  download with its size, Speech Recognition access, Hex), and local models carry their Hugging Face `maker` while
  Model Icons is on. The app's one `ModelMenu` (composer and Default Models) words the step and runs the ones it can.
- **App side:** each pane has a view model on `SaveTracker` (`load`, `run`, `report`) and lays out with the shared kit
  (`SettingsPage`, `SettingsSection`, `SettingsRow`, `FormSheet`, `EditableList` as a native table, `CommitField`,
  `ModelMenu`). Loading follows docs/design-system.md §6: first load crossfades once, later loads refresh in place.

## What the Mac app supplies (ADR 0002)

Traits the backend calls and the Mac app implements through UniFFI callback interfaces (the iPhone app too for `AppleSpeech` and `DuplexAudio`, which `crates/wire` exports): `AppleOnDeviceModel`,
`AppleSpeech`, `DocumentReader`, `CalendarSource`, `NotesStore`, `Notifier`, `AppLauncher`. Without one, the feature reports itself unavailable in
`capabilities()`; the CLI runs with none. Spotlight, the menu bar, shortcuts and `roci://`
links are the Mac app's own, on events and `api` calls (ADR 0011). So are its actions in Spotlight and Shortcuts (`Platform/AppIntents`): each runs a link's `UrlAction` through
`AppSession.perform`, `ShellViewModel.addTodo`, or (Siri's search, macOS 27) `showSearch`. Imported audio other than WAV is converted by the
Mac app before it reaches `transcription` (core decodes WAV only).

## Identity and existing data

Core never names the app (ADR 0012): `Paths` (folders and the database file) and `KeychainItem` are given at startup;
the values live in the root `Cargo.toml`'s `[workspace.metadata.identity]`. The schema is v37; databases from v10 on are
upgraded in place, one way, and a newer one is refused. JSON already stored keeps its field names (ADR 0015).

## Errors

`core::Error` and `ai::Error` each carry a stable snake_case code (ADR 0007); `ApiError { code, message }` passes it on
unchanged. The app keys its messages on `code`; `message` is for logs.

## Build

See `BUILDING.md`. The toolchain is pinned (Rust 1.100.1, `rust-toolchain.toml`); `.cargo/config.toml` gives every
binary the `/usr/lib/swift` rpath that ScreenCaptureKit's Swift bridge needs; `scripts/build-xcframework.sh` builds
`app/Sources/FFI` and the Swift bindings in `app/Sources/Bindings`.
