# 0043. Voice conversations run on the parts Roci has

Status: accepted, 2026-12-25.

## Context
Talking with Roci needs a model that hears, one that thinks and one that speaks, on a Mac that may have 16 GB, without Roci hearing itself or cutting people off. Speech-to-speech models do it in one piece, but the local ones can't use tools well and the cloud ones take the sound off the Mac.

## Decision
- One loop from what is already here: the transcription model, the chat's own model, the Read Aloud voice. A spoken question goes through `stream_chat` like any other, so history, tools and approvals are the chat's. `ChatInput::voice` marks it: its prompt asks for words to be heard, and tools that make something to look at are left out.
- `core::conversation` holds the rules as one plain function: a state and a message in, a state and actions out. `api::conversation` is the one task that calls it and the only one that changes a conversation. Everything else sends it messages.
- Every message about a reply carries its turn's number, and each turn has one `CancelToken`. An old reply can't speak over a new one.
- Playback pauses at any sound and goes on from the same place unless words follow that ask for the turn. "Mm-hmm" and "okay" don't, except after Roci asked something.
- A question stays open until its answer is heard: going on talking replaces it (`SpokenTurn::goes_on`). An interrupted reply keeps only what was heard, before the next question is sent.
- A conversation holds the Mac's models (`core::models::reservation`). Until it ends nothing else is loaded, and jobs wait. It also holds the microphone, as `MicHolder::Conversation`.
- Sound goes both ways through one engine, behind the `DuplexAudio` trait: Apple's voice processing removes the speakers from the microphone only when it plays them. The microphone's own sound is the clock that playback, the words and the form follow, so nothing polls.
- Word times are a sentence's length shared among its words. Every sentence starts exact, so an error can't add up.
- A voice never approves anything: anyone in the room could say yes.

## Consequences
- Meeting search matches words, not meaning, until the conversation ends.
- The GPU can't be ordered between Roci and llama-server, so the voice makes one sentence ahead and no more.
- A local chat model takes a while to load the first time. What is said meanwhile is kept and asked once it is ready.
- Read Aloud, dictation and recording are refused during a conversation, and it is refused during them.

## Amendment, 2026-12-26: one limit and one backup for every voice
- `core::speech::Speech::speak_in` is the one way to a voice, and gives each a time in step with its words (`voices::find_time_limit`). A voice has 30 s for one whole sound, what LiveKit gives its ElevenLabs voice; a downloaded one 60 s, the server's 30 s to start and then the same; a file being saved 60 s, as the Mac voices always had.
- `ReadingVoice` holds the voice of one conversation or one Read Aloud reply. Its `Backup` says when a system voice takes over that sentence and all after it, and the app is told once that voice speaks (`VoiceChanged`, `Event::SpeechVoiceChanged`): in a conversation always, in Read Aloud when the voice is down or doesn't answer. There, what the user can put right (a key, a deleted voice) comes back as its error. A sample and a saved file have no backup.
- Stopping Read Aloud drops the sentence being made.
- `ReplyEnded` says a reply is over. The state alone doesn't: it is `Listening` while a cough is checked.
- `VoiceAwaited` says a reply is written and waits for its voice, so the screen no longer names the chat model.
- `api::conversation::times` logs one line a turn: how long hearing, answering and voicing took, never the words.
- A sound the audio engine can't play is shown, not said again in another voice: the voice wasn't at fault.
