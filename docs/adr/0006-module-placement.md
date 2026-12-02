# 0006. Where the conventions don't name a module

Status: accepted, 2026-12-02

## Decision
- **core::meetings:** meetings, transcripts and summaries, notes, categories, to-dos and their reminders, call-link matching, reminder timing, call detection. To-dos without a meeting live here too.
- **core::sessions:** chats, and the sidebar list that merges meetings and chats by time.
- **core::transcription:** dictations, as well as transcription itself.
- **core::settings:** the key–value settings and the AI provider rows; **core::secrets** seals and opens their API keys.
- **core::store:** opening the database, schema and migrations, storage usage, retention purges.
- **core::search:** each source's index state and related sources, as well as search and the indexer.
- **core::models:** AI token usage and cost (`models::usage`), next to the model catalog and models.dev prices.

## Consequences
No new top-level core module is added. Submodules (`models/usage.rs`) are used inside the listed names.
