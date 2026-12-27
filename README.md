<p align="center">
  <img src=".github/assets/icon.png" width="128" height="128" alt="Roci app icon">
</p>

<h1 align="center">Roci</h1>

<p align="center">Meeting notes, chat and dictation for the Mac. Private, with no account.</p>

<p align="center">
  <a href="https://getroci.app"><img alt="Download for Mac" src="https://img.shields.io/badge/Download_for_Mac-a9461f?logo=apple&logoColor=white"></a>
  <img alt="Needs macOS 26 and Apple silicon" src="https://img.shields.io/badge/macOS_26,_Apple_silicon-444444">
  <img alt="Built with Swift" src="https://img.shields.io/badge/Swift-444444?logo=swift&logoColor=white">
  <img alt="Built with Rust" src="https://img.shields.io/badge/Rust-444444?logo=rust&logoColor=white">
</p>

<p align="center">
  <img src=".github/assets/home.png" alt="Roci's home view" width="860">
</p>

## What it does

**Capture**

- **Meetings.** Roci records your mic and the call, with no bot on the call. You get a transcript, a summary, chapters
  and to-dos. Click a chapter to hear it. Fix a wrong name once, and it is fixed everywhere in that meeting.
- **Dictation.** Speak, and Roci types in any app.

**Ask**

- **Chat.** Ask about your meetings and files. Answers link to where they came from. Type @ to name a meeting, person,
  file or tool.
- **Voice.** Talk with Roci, and it talks back. Cut in any time.
- **Artifacts.** Ask for a diagram, a calculator or a timeline, and Roci builds it beside the chat.

**Stay on top**

- **Agenda.** Your late to-dos, your next meeting, and what others owe you.
- **Suggestions.** A new chat shows what is worth doing now, such as your next meeting. You can turn them off.
- **People and projects.** Who and what you work with. Names Roci only heard wait for your yes.
- **Routines.** Roci can plan your morning, brief you before a meeting, or review your week. It uses only what you allow.
  Routines run while Roci is open and your Mac is awake.
- **Skills.** Say how you like a job done, once. Chat and routines follow it.

**Find**

- **Knowledge.** Add your own files for chat to read. Mark up PDFs, and your marks are saved in the file.
- **Search.** Press ⌘K to find any meeting, chat or dictation.

<p align="center">
  <img src=".github/assets/meeting.png" alt="A meeting in Roci, with its summary, decisions and to-dos" width="860">
</p>

## Made for the Mac

Roci is a native Mac app. It works with the Apple apps you already use.

- **Calendar.** Get a reminder before each meeting, and record it with one click.
- **Reminders and Notes.** Keep to-dos in sync, and save meetings as notes.
- **Spotlight and Shortcuts.** Start a recording, ask a question or add a to-do from anywhere.
- **Apple Intelligence and Apple Speech.** Use Apple's own models, on your Mac.

An iPhone app that pairs with your Mac is being tested. It can pair with more than one Mac, and you switch between them in
one tap. It isn't out yet.

<p align="center">
  <img src=".github/assets/people.png" alt="People &amp; Projects in Roci, shown as a graph" width="860">
</p>

## Models

You pick the model for each job.

| Where it runs | What you can use |
|---|---|
| **Your Mac** | Apple's models, or an open model you download |
| **Your server** | Ollama, LM Studio, or any server that works like OpenAI's |
| **Cloud, for chat** | OpenAI, Anthropic, Google Gemini and more, with your own key |
| **Cloud, for speech** | Deepgram, AssemblyAI, ElevenLabs and more, with your own key |

## Privacy

- Roci keeps your meetings, chats and recordings on your Mac. It has no server of its own, and no tracking.
- If you pick a cloud model or connect an app, what it needs goes to that company.
- Your keys are locked with the macOS Keychain.
- An artifact's page is shut off from the web. A link in it opens only when you say yes.

Read the full [privacy policy](https://getroci.app/privacy).

## For developers

The app is SwiftUI, on a Rust core. See [how to build it](BUILDING.md), [how it fits together](docs/architecture.md) and
[every version](https://github.com/pareekshithbompally/roci/releases).

I share Roci as it is, so I can't take issues or pull requests. You're welcome to fork it.

## License

[MIT](LICENSE). See also the [third-party notices](THIRD_PARTY_NOTICES.md), the [name and icon rules](TRADEMARK.md) and
[how to report a security problem](.github/SECURITY.md).
