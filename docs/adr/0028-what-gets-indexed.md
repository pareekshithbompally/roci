# 0028. What gets indexed: long free text is indexed, records are looked up

Status: accepted, 2026-12-08

## Context
`roci_knowledge`'s find reaches six sources. Three go through the search index (pieces with embeddings and full-text search); three are
read from the database directly. The rule behind the split was never written down, and the question came up whether
chats belong in the index at all.

How others do it (read 2026-12-08):
- Claude keeps two layers: memory, a set of topics the user can see and edit; and a search over past chats, run as a
  tool call whose results link back to the chats. Incognito chats are never searched (Claude Help Center).
- ChatGPT keeps saved memories (what the user asked it to remember) apart from chat history, which it draws on by
  relevance and cites as Sources. Temporary chats are excluded (OpenAI Help Center).
- A controlled study of six memory systems that build explicit memory from chats (extracted facts, summaries, links)
  found "no consistent advantage over strong raw-history RAG baselines", at construction costs "reaching hours per
  conversation"; retrieval, not memory construction, was the bottleneck (Zhou et al., arXiv 2610.24671).

## Decision
- **Indexed: long free text, where a question needs meaning and the passage that holds the answer.** Meetings (title and
  summary, transcript, notes), documents kept in Knowledge (a PDF's pages, a text file whole) and chats (each question
  with its answer).
- **Looked up directly: short records with fields.** To-dos (text, owner, due date, done), memories (a handful of
  sentences, also sent in the prompt) and knowledge entities (people, organisations, projects, topics, found by name).
- **A chat is indexed with both sides.** "What did you tell me about X" needs the answers; the study compares against
  raw history of both. find searches chats only when asked (`in: chats`), so earlier answers aren't taken for meeting
  facts.
- **No memory is built from chats automatically.** Memories are what the user or the model proposes and the user
  confirms.
- **The index is namespaced by owner kind.** Every piece carries `owner_kind` (`meeting`, `chat`, `file`), its owner's
  id and its piece type; each find scope searches one kind.

## Consequences
- A new kind of content is indexed only if it is long free text a question needs passages of; a new record type gets a
  direct lookup.
- To-dos and memories get word matching, not meaning. If either grows past what fits a direct lookup, it is the next
  candidate for the index.
- If a private chat mode is ever added, its chats are never indexed or searched (as Claude's and ChatGPT's are not).
- Sources from Roci's own data (meeting, document and chat citations) are not shown yet: the Mac app shows web sources
  only. The citations are already produced for meetings and documents; the Sources UI is parity work (P135–P141), and
  chats join it as a third kind when it is built.
