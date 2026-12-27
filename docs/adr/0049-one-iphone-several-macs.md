# 0049. One iPhone, several Macs, one open at a time

Status: accepted, 2026-12-27. Changes ADR 0030 and 0044 ("one paired Mac") and 0046 (whose dictation a waiting one is).

## Context
An iPhone held one pairing. A second Mac replaced the first, and every waiting dictation went to whichever Mac connected
next: words said for the one at work would have reached the one at home.

## Decision
- **A Mac is its public key**, never its name. The iPhone has a key of its own for each, so no two Macs can tell it is the
  same iPhone. Pairing again with a Mac uses the same key, and changes its entry in place.
- **One Mac is open at a time.** A switch makes a new `Remote` and a new `PhoneViewModel`; nothing is reset by hand.
- **What came from a Mac is kept under its key:** a Keychain item, a folder of saved items, a folder of files, the answer
  about its AI companies. Speech models, languages, the microphone's time and permissions are the iPhone's, and shared.
- **`Remote::leave` ends a turn**, before the next begins. Nothing more is sent to that Mac or saved from it, even while
  something still holds it. It isn't left to memory being freed.
- **A waiting dictation names its Mac** (`dictations.computer`, schema v37). Unmarked is the open Mac's; leaving marks them. A
  Mac is sent its own and the unmarked ones. A computer's own rows never use the column.
- **The vocabulary follows the open Mac.** It is taken from that Mac's saved copy as it opens, so it works offline. A late
  answer from the Mac before can't put its words back: `Saved` checks that it is open under the lock that closes it.
- **Not while something is said.** A dictation or a conversation belongs to the open Mac, so a switch is refused until it ends.
- **Removing erases that Mac's copies and pairing.** Dictations it hasn't got stay on the iPhone, to copy or delete, and go
  to no other Mac. Pairing with it again sends them.

## Consequences
- The connection's protocol is unchanged: to a Mac, this is one more iPhone, and released Macs need no update.
- The column is in core's schema, so the Mac's database is upgraded too, one way. The other choice was a second queue.
- If the iPhone's own dictations can't be opened, switching is refused: they couldn't be marked.
- Removing a Mac on the iPhone doesn't tell the Mac, which lists the iPhone until it is removed there.
