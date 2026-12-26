# 0047. The iPhone's keyboard listens by itself

Status: accepted, 2026-12-27. Changes ADR 0046's "the keyboard is thin" and adds a second exception to ADR 0035.

## Context
The keyboard asked the app to listen, and opened it whenever its microphone was closed. The owner wants to dictate without
leaving the app being written in. iOS gives an extension no microphone, but gives one to a web page inside it.

## Decision
- **One hidden page.** `KeyboardMicrophone` holds a web view of one point that runs `Microphone.html`: it opens the
  microphone, and passes 16 kHz sound and the three voice bands on. It loads nothing else, stores nothing and is never seen.
  This is the only web view besides `SandboxedWebView`, and only the keyboard has it.
- **Apple's speech model writes.** Roci's own models don't fit in a keyboard's memory. `LiveTranscription` and
  `SpeechTranscriber+Language` are the Mac's own files, compiled into the keyboard too. The keyboard gets the model itself:
  iOS keeps count of them for each process. The sound is never written to a file.
- **The keyboard follows the model chosen.** Apple Speech stands in the app's list beside its own models. While it is chosen,
  downloaded yet or not, the app tells the keyboard which language it writes (`KeyboardLink.appleLanguage`), and the keyboard dictates by itself.
  With another model chosen there is none, and the keyboard asks the app, as before.
- **One Apple adapter.** core's `AppleSpeech` trait is exported by `crates/wire`, so the Mac and the iPhone hand the backend
  the same `AnalyzerSpeechRecognizer`. The iPhone asks for no Speech Recognition permission: `SpeechAnalyzer` runs without it.
- **It says why it can't.** No memory, no permission, no model: one line, and the next tap goes to the app. The app never
  opens on the first tap of a dictation Apple's model can write. While the app's microphone is open, the app still listens.
- **One page for the process**, taken out of a keyboard that goes, and thrown away when it stops answering.
- **Words are kept** when the keyboard goes mid-dictation: they are finished and held for the next one, if iOS lets it run.

## Consequences
- Apple documents no microphone for keyboards; an iOS update can end this. The app's way then remains.
- Lockdown Mode turns the page's microphone off.
- Apple's model writes one language at a time: the first of those spoken that it knows. Choosing it adds the iPhone's own
  language when it knows none of them.
- Dictations made in the keyboard aren't kept in Dictations yet.
- Speed, memory and accuracy have not been measured on an iPhone.
