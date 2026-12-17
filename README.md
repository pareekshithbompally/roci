<p align="center">
  <img src=".github/assets/icon.png" width="128" height="128" alt="Roci app icon">
</p>

<h1 align="center">Roci</h1>

<p align="center">Private meeting notes, dictation and AI chat for the Mac.</p>

<p align="center">
  <img alt="macOS 26" src="https://img.shields.io/badge/macOS-26-000000?logo=apple&logoColor=white">
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue">
</p>

<p align="center">
  <img src=".github/assets/home.png" alt="Roci's home: chat, recent meetings and Record" width="860">
</p>

## What it does

- **Records meetings.** Your microphone and the call's audio. The transcript appears while you talk. When another app
  starts a call, Roci offers to record it; a calendar meeting's reminder has a Record button.
- **Transcribes on the Mac and summarizes** with the text model you pick: a summary, action items and to-dos, and your
  own notes filled in from what was said. Transcription never goes to the cloud: on-device models, Hex or Apple speech.
  Save a recording for later and summarize it when you want.
- **Chat.** Ask about your meetings, your files or anything else, with any model you've added. Answers about a meeting
  point back to the meeting and the moment. Replies can make images and read themselves aloud. Add MCP servers, local or
  remote, to give chat more tools, or paste a server's configuration and let chat set it up. Chat can change Roci's
  settings too; you approve each change.
- **Dictation.** Speak into any app with the same speech models. Every dictation is kept and searchable.
- **Knowledge.** Add documents or save answers as notes. Chat reads them, and its answers cite the page.
- **Gallery.** Every image and audio clip a chat made or you saved, with how it was made.
- **To-dos.** From meetings, chat or your own typing, with reminders. They sync with Apple Reminders.
- **Upcoming.** Your calendar's week, with a reminder before each meeting.
- **Apple Notes and Calendar.** Ask the chat to write or find a note, or to look up, add or change an event (you confirm every change). Each meeting can be kept as a note too, updated when the meeting changes and left alone once you edit it.
- **Search.** ⌘K finds meetings, chats and dictations by keyword and by meaning, in the app's own database.
- **People & Projects.** Each meeting adds the people, organizations and projects it discussed, and how they relate. Each
  has a page with its open to-dos, meetings and what you asked Roci to remember, and they all show as a graph. Before a
  meeting, its event shows what is open between you and the people in it.
- **Tracks what AI costs.** Every call is logged with its tokens or audio minutes and priced from models.dev or from your
  own price. Usage shows cost by model, by use and over time.
- **Works with coding agents.** They can connect to Roci's own MCP server to use its tools.

<p align="center">
  <img src=".github/assets/meeting.png" alt="A meeting in Roci: transcript beside the AI summary" width="860">
</p>

## Models: on the Mac, on your server, or in the cloud

| Where | What runs there |
|---|---|
| **On this Mac** | Chat and search embeddings on [llama.cpp](https://github.com/ggml-org/llama.cpp). Speech recognition on [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp). Read aloud with a voice model or the system voices. Apple Intelligence and Apple Speech. Nothing leaves the Mac and nothing is charged. |
| **Your own server** | Any OpenAI-compatible server on your network, such as Ollama, LM Studio, Jan, llama.cpp, vLLM or SGLang. |
| **Cloud** | OpenAI, Anthropic, Google Gemini, OpenRouter, Mistral, Groq, Deepgram and ElevenLabs, with your own API key. |

What each model can do (text, images, audio in and out) and what it costs come from [models.dev](https://models.dev).
A small built-in list covers the models it doesn't list yet.

<p align="center">
  <img src=".github/assets/providers.png" alt="Settings › Providers" width="860">
</p>

## Personalization

Your own instructions and saved prompts, and a memory of what you've told it. Say which languages you speak, add
a vocabulary of names and terms so transcripts spell them right, and tune the models you run.

<p align="center">
  <img src=".github/assets/personalization.png" alt="Settings › Personalization" width="860">
</p>

## Privacy

There is no account, no Roci server and no sync. Meetings, chats, recordings and settings are kept in one SQLite database
on your Mac. API keys are encrypted in it with a key held in the macOS Keychain. Audio and text go only to the models you
choose.

## What it doesn't do

- It doesn't join calls as a bot. It records on your Mac.
- iPhone and iPad come after the Mac; `ios/` is a placeholder for now.

## Built with

A Rust backend (`crates/`) holds the database, recording through Core Audio taps, transcription, search, the knowledge
graph, every model call and the MCP host and server. A native SwiftUI app (`app/`, `macos/`) calls it through UniFFI
and uses Apple's frameworks for the calendar, reminders, notifications, Apple Intelligence, Apple Speech and Quick Look.
The database is SQLite, with sqlite-vec and GraphQLite for search and the graph.

Roci is built with the help of AI coding agents. Portions of the code are ported from [Jan](https://github.com/janhq/jan) and [Hex](https://github.com/anomalyco/hex),
under their licences (see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).

## Download

The latest Mac app is on the [Releases](https://github.com/pareekshithbompally/roci/releases/latest) page. It needs macOS 26
or later on Apple silicon.

## Build from source

See [BUILDING.md](BUILDING.md) for what to install and how to build and test it. `docs/conventions.md` and
`docs/architecture.md` describe how the code is laid out.

## Contributing

Roci is a personal project that I share as-is. **I'm not able to take on issues or pull requests**, but you're welcome to fork it and make it your own.

## License

MIT. See [LICENSE](LICENSE), [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and [TRADEMARK.md](TRADEMARK.md) for the
name and icon. Security reports: [SECURITY.md](.github/SECURITY.md).
