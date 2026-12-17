# Docs

How Roci is built and why. Start with `architecture.md`, then the rules for what you're changing.

| File | What it holds |
|---|---|
| [`architecture.md`](architecture.md) | The crates, the app and how a chat turn, a meeting and a search run |
| [`conventions.md`](conventions.md) | How code is written, named and laid out |
| [`UI.md`](UI.md), [`design-system.md`](design-system.md) | How UI work is done, and the tokens and components it uses |
| [`testing.md`](testing.md) | What to test and how |
| [`release.md`](release.md) | How to cut a release |
| [`adr/`](adr) | One decision per file, numbered; a later change is an amendment at its end |
| [`parity.md`](parity.md), [`migration.md`](migration.md) | Every feature of the old app and where its code went |
| [`handoff/`](handoff), [`reviews/`](reviews) | Notes from the rebuild, kept for history |

Plans, mocks and investigations (`plans/`, `investigations/`) stay on the owner's Mac and are git-ignored. What they
decide is written in the files above, so the code and these guides don't point to them.
