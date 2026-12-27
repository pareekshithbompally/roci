# 0048. In the iPhone app, the Mac hears and speaks

Status: accepted, 2026-12-27. Builds on ADR 0043 (voice conversations), 0044 (the connection) and 0046 (dictating on the iPhone).

## Context
Chats in the iPhone app already run on the Mac. Talking wasn't there at all, and dictating used only the iPhone's smaller
models. The owner's rule: in the Roci app, the Mac does the work; in the keyboard, the iPhone does.

## Decision
- **The iPhone is the Mac's microphone and speaker.** The conversation is the Mac's own, unchanged: it knows only the
  `DuplexAudio` trait, and `DeviceAudio` (`crates/api`) is a second one, whose orders go to the device and whose sound and
  position come from it. The iPhone runs the Mac app's own engine file, `VoiceProcessingAudio`, and the same views.
- **Dictating stays the iPhone's.** Its microphone and its `DictationSession` record; the Mac is one more live stream
  (`OutsideStream`). Refused, silent for 2 s or lost, the iPhone's own model writes instead, from the first word said. The
  Mac keeps nothing; the dictation is saved and sent as before.
- **One new frame, two new calls.** `Head::Input` carries a device's next piece for a call, in order; `converse` and
  `transcribe_speech` answer with events. Sound is 16-bit mono, with no codec.
- **A slow line counts as a lost one.** A piece that can't be sent within 2 s ends the call. The Mac ends a conversation
  after 5 s without sound, muted or not, and frees its models.
- **An older Mac is never sent sound.** It says nothing of `device_sound`, and refuses both calls before any piece is sent.
- **The Mac's own work comes first.** A device's dictation holds no microphone here, but it does hold the speech model: it
  is dropped as the Mac starts to dictate, talk or record (`DeviceWriting`), and the iPhone writes it.
- **One use at a time.** An iPhone's conversation holds the Mac's microphone and models as the Mac's own does. A device is
  told `computer_busy`, never offered Switch; the Mac's Switch ends the iPhone's conversation.
- **Only the exception is said.** "On this iPhone", "Mac lost. This iPhone will finish.", "Voice ended". Nothing when the Mac works.

## Consequences
- `remote` uses core's conversation hold, besides its dictating.
- Sound over TCP can stall on a poor line. WebRTC was left out: a second connection and a large library. If the times on
  mobile data are bad, compress the sound first.
- The keyboard spells the vocabulary's Sounds Like terms by itself (`Respelling`): it has no backend. Its rules must follow
  `transcription/vocabulary.rs`.
- A call or Siri ends a conversation. A dictation goes on as any does.
- Delay, echo and mobile data have not been measured on an iPhone.
