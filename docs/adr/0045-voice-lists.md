# 0045. A company's voices come from the company

Status: accepted, 2026-12-26.

## Context
Roci listed each cloud company's voices by hand. The lists went out of date, and voices a user made at a company never showed. A voice could be heard only after it was chosen.

## Decision
- A company that lists its voices is asked for them: Gemini, Grok and Mistral. Roci names only the default voice of each. OpenAI and Groq have no list to ask for, so Roci names theirs, and the user can type another voice's id.
- Rig has no such call, so `ai::providers::voice_list` declares it in Rig's own way: the operation `VoiceListing` and one wire, `VoiceListWire`. A provider's file says only its address, its key's header, its page fields and how a voice reads. Every page is followed, or the whole list is a failure.
- `core::fetched` keeps what a service lists: one file with the time it was fetched, written whole, old after a day or once marked stale. models.dev's facts and the voices share it. The voices are in `cache/voices-<provider>.json`: they can always be fetched again, so they aren't in the database.
- `list_voices` never goes to the network and `refresh_voices` does, so a page shows what is known and then asks. A list is asked for again when a voice page opens and it is a day old, or when a key is saved: the new key marks it stale, so a failed ask is tried again. A failed or empty answer leaves the kept list and its date.
- A chosen voice the company no longer lists stays chosen and is shown as gone (`VoiceList::gone`), by the name it had: the kept file remembers dropped voices. Only the user picks another.
- The engine and its voice are saved in one change: a voice means nothing without its engine.
- Mistral's own voices are kept by slug, as its documents ask, so voices saved before still match.

## Consequences
- No event says a list changed: the page asks when it opens and waits for the answer. A page already open doesn't see a list another one fetched.
- Grok keeps the user's own voices on a second list. Both are read, or neither: none of this has been tried with a real key.
- OpenAI's and Groq's lists are checked before a release (`scripts/check-voices.py`, docs/release.md).
- A voice made at OpenAI can't be used: OpenAI takes it as an object, and Rig sends text.
