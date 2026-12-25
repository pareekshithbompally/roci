# 0038. Routines run skills by themselves

Status: accepted, 2026-12-22.

## Context
Everything the app did waited for someone to start it. Work that repeats (following up a meeting, preparing the next one, reviewing the week) needed a prompt each time.

## Decision
- A routine is what to do plus what starts it. What to do is a request in the user's words, a skill, or both (a skill was required until schema v35, 2026-12-25: one-off jobs filled the list of skills). One skill at most: two would be two goals for one result. It starts by: a schedule, a time before a calendar meeting, a meeting's first summary, or Run Now. Its triggers are a fixed list in `core::routines::triggers`; a skill can't start itself.
- The model decides how to do the work. Code decides when it runs, what it may touch and when it stops.
- `routines` and `runs` (schema v33) hold the plan and the history. A run owns one chat (`chats.run_id`), so its messages, files, artifacts, cost and approvals are the chat's own. A run is unique per routine and occasion, so nothing runs twice.
- One worker (`api::routines::worker`) carries out one run at a time, never during a recording. It sleeps until the next deadline and wakes on events. A schedule missed while the Mac slept runs once, if less than half the time to its next one has passed. A run cut off by a quit is tried once more.
- A routine names its tools. Allow is the user's standing yes for that tool; Ask Me keeps the call as a card (`HeldTool`, `Proposal::Call`) and makes exactly that call once approved. A connected app's tools start as Ask Me. A tool not named isn't offered, and chat's "Always allow" doesn't apply.
- Changes to to-dos, memory, the calendar and notes always wait for the user, as in chat. A run can't make or change skills, routines or settings.
- Every run keeps to three limits: tool calls, minutes, and what all runs may cost in a day. Calls with no known price aren't counted.
- Deleting a routine deletes its runs and their chats. A chat the user replied in stays, as their own.
- A run is told the routine's last result, looked up from that run's chat and never copied: a schedule or Run Now builds on the last one, a meeting brief on the last for the same calendar event, and a meeting's follow-up on none. A correction in a result's chat becomes a proposed change to the routine's request, never to its skill (2026-12-23).
- `roci_routine` drafts, changes and reads routines in chat; nothing is saved without its card. Try It saves the draft turned off and runs it once. It also starts a saved routine when the user asks, without a card, as Run Now does (2026-12-25).

## Consequences
- Routines run only while the app is open and the Mac is awake. There is no background service: a second process would write the same database and need its own permissions. Open at Login is offered once.
- On-device chat models run in llama-server, a process of its own, so a run and a chat share it in turn; the GPU turns in `core::models` don't order them.
- A wrong result can mislead the next run; it is told to check it with its tools.
- An allowed tool that sends data out could be misled by something the run read. That is why Ask Me is the default for connected apps.
