# 0046. The iPhone dictates with core's own engine

Status: accepted, 2026-12-26. Changes ADR 0030 (the iPhone keeps no database), ADR 0016 (one writer, four readers) and
ADR 0044 (a phone's build carries no backend), for dictation only.

## Context
The owner wants to dictate on the iPhone, in the app and in any other app, with the Mac off. What was said without the Mac
must reach it once.

## Decision
- **One engine.** `crates/remote` opens core's own `Models`, `Transcription` and `DictationSession` over a small database,
  `speech/dictations.db`. There is no second engine, download or queue. The phone offers three models
  (`PHONE_SPEECH_MODELS`), and Apple's beside them (ADR 0047).
- **The table is the queue.** A dictation is a row of core's `dictations` until the Mac has answered `save_dictation`, then
  it is deleted. The Mac keeps an id once, so one sent twice is one dictation. Sending starts on two events: connected, and
  dictation saved. No timer looks for work. Unpairing leaves the rows, and each
  goes only to the Mac it was said for (ADR 0049).
- **Lean.** On iOS the database has one reader. One speech model is in memory, for a minute after its last use, or for as
  long as the microphone is kept open.
- **The GPU is left before the background.** iOS ends an app that uses it there. `models::gpu` has a place: `leave_gpu`
  lets the running turn end, frees the model and sends what follows to the CPU, until the app is in front again.
- **The microphone kept open.** `transcription::mic_session` holds it for the time the user picked (15 minutes at first,
  0 for never) and drops what it hears while nobody dictates. It is what lets the keyboard start a dictation without
  opening the app. A call or Siri ends it. The connection to the Mac rests while only the microphone keeps the app running.
- **The keyboard is thin** (changed by ADR 0047: it listens itself where it can). iOS gives a keyboard little memory and no microphone. It asks the app through their App Group
  (`KeyboardLink`), each write waking the other side, and types the words left for it. When the app doesn't answer, the
  keyboard opens it by link.

## Consequences
- An iPhone build compiles core, llama.cpp and transcribe.cpp, and is larger.
- Opening the app from a keyboard has no public call. It asks the keyboard's own `UIApplication` by name; an iOS update can
  end that, and so can App Review: guideline 4.4.1 says a keyboard must not launch other apps besides Settings. The
  keyboard then says to open the app by hand.
- Going back to the app being written in is the user's own swipe.
- The CPU's speed, memory and battery use have not been measured on an iPhone.
