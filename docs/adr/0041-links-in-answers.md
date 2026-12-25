# 0041. An answer links to the passages it used

Status: accepted, 2026-12-25.

## Context
A chat's Sources list opens a document at the words an answer drew on, but nothing in the answer said which fact came
from where. Some providers have citations of their own, each in its own shape, and most local models have none.

## Decision
- A passage found in a document comes with a ready-made Markdown link, `[p. 12](passage:3fa1c2)`, which the model
  copies after the fact. The key is a short hash of the document, page and words, so it is the same in every search.
- `core::search::passage` owns the links: making, keeping, finding and stripping them. `CitationFilter` holds back a
  link that is still arriving and drops one whose key the chat never gave.
- A click asks `find_passage`, which looks the key up in the chat's saved citations and picks the words by the sentence
  the link follows.
- What leaves the chat (Copy, Read Aloud, a saved note, an export) has its links taken out.

## Consequences
- Every model gets links the same way, and nothing new is stored.
- They are ordinary Markdown, so the code that streams an answer didn't change.
- A model may leave a link out. The answer then reads as before, and the Sources list still opens the passage.
