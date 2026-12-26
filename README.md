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

- **Meetings.** Roci records your mic and the call, with no bot on the call. You get a transcript, a summary and to-dos.
  Chapters split the transcript. Click a chapter to hear it and see its words, or copy just that part.
  Not happy with the result? Redo it with another model, the right names, or a note on what to change.
  You can bring the old version back. Did it get a name wrong? Right-click it in the text and correct
  it once. It is fixed in the title, transcript, summary and to-dos.
  As a meeting plays, the words you hear stand out.
- **Chat.** Ask about your meetings and files. Each answer links to the meetings it used.
- **Artifacts.** Ask chat to show you something, and it builds a live page beside the chat: a diagram you can drag,
  a small calculator, a timeline. Ask for changes, or edit it yourself. Each one is kept in the Gallery.
- **Dictation.** Speak, and Roci types in any app.
- **Voice.** Talk with Roci, and it talks back. Cut in any time and it stops. What you both said is kept in the chat, up
  to the last word you heard. Hearing you and speaking happen on your Mac, unless you pick a cloud model for speech.
  Hear a voice before you choose it: a cloud company's needs your key, and a model on your Mac its download.
- **Agenda.** See what needs you today: late to-dos, your next meeting and who is in it, and what others owe you.
  Its tabs hold your to-dos, your calendar, and the people and projects you work with. Fill in
  your own card once, and Roci knows which to-dos are yours.
- **People.** People holds who you work with. Guests from your calendar are added for you. A name Roci only heard
  stays with its meeting, until you add it or link it to someone. Or ask chat to look through the names, and tick the
  changes you want.
- **Routines.** Roci can do a job by itself: plan your morning, brief you before a meeting, follow up after one, or
  review your week. Ask chat to make one, or set it up yourself. You choose what each one may use, and it asks before it
  changes anything. Routines run while Roci is open and your Mac is awake.
- **Skills.** Tell Roci how you like a job done, once. Chat and your routines follow it.
- **Type @.** Name a skill, tool, app, meeting, person, project, file from Knowledge, or chat right in your sentence, and chat uses it.
- **Knowledge.** Add your own files, and chat can read them. Click a source, or a link in the answer, to
  see the words it came from. Mark up PDFs in Knowledge. Your marks are saved in the file.
- **Search.** Press ⌘K to find any meeting, chat or dictation.

<p align="center">
  <img src=".github/assets/meeting.png" alt="A meeting in Roci, with its summary, decisions and to-dos" width="860">
</p>

## Made for the Mac

Roci is a native Mac app, built with SwiftUI. It works with the Apple apps you already use.

- **Calendar.** Get a reminder before each meeting, and record it with one click.
- **Reminders.** Keep your to-dos in sync.
- **Notes.** Save each meeting as a note.
- **Spotlight.** Find a meeting, start recording, ask a question or add a to-do from anywhere on your Mac.
- **Shortcuts.** Use the same actions in your own shortcuts.
- **Apple Intelligence.** Chat with Apple's own model, on your Mac.
- **Apple Speech.** Turn speech into text, on your Mac.

iPhone and iPad will come later.

<p align="center">
  <img src=".github/assets/people.png" alt="People &amp; Projects in Roci, shown as a graph" width="860">
</p>

## Models

Pick the model for each job. Speech turns into text on your Mac, unless you pick a cloud model for it.

| Where | What you can use |
|---|---|
| **Your Mac** | Apple Intelligence, or an open model you download |
| **Your server** | Ollama, LM Studio, or any server that works like OpenAI's |
| **Cloud** | OpenAI, Anthropic, Google Gemini and more, with your own key |
| **Cloud speech to text** | Deepgram, AssemblyAI, ElevenLabs and more, with words as you speak |

## Privacy

Your meetings, chats and recordings stay on your Mac. Roci has no server of its own. If you pick a cloud model, the text
or audio it needs goes to that company. Your keys are locked with the macOS Keychain.
An artifact's page runs on your Mac, shut off from the web: it can't load pages, pictures or scripts from it, and a link opens only when you say yes.

## For developers

- [BUILDING.md](BUILDING.md): how to build and test Roci.
- [docs/architecture.md](docs/architecture.md): how the code fits together.
- [Releases](https://github.com/pareekshithbompally/roci/releases): every version.

The app is SwiftUI, on a Rust core. I share Roci as it is, so I can't take issues or pull requests. You're welcome to fork it.

## License

[MIT](LICENSE). See also the [third-party notices](THIRD_PARTY_NOTICES.md), the [name and icon rules](TRADEMARK.md) and
[how to report a security problem](.github/SECURITY.md).
