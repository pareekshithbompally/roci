# 0040. "@" names anything a message can use

Status: accepted, 2026-12-24.

## Context
The composer had two popups that grew apart: "@" attached a meeting or file, "/" pasted a skill's whole text over the
draft. Tools and connected apps couldn't be named at all. Each kind had its own search, its own field in the message and
its own way to the model.

## Decision
- A **reference** is a kind, an id and a name. `api::references` owns the one list, its order and why something can't be
  used; `core::search::names` is the one search by name, for ⌘K's people, the people pickers and chat's own tool too. A new kind is one more entry in each.
- In a sentence it is a token, one character of the text, so the message box is the system text view (`TokenField`).
  Its name is in the message's words; its place is kept as UTF-8 bytes, and one that no longer fits is shown as a chip.
- Things to read are put in the message when it is sent. Things to use are invited, never forced: a tool named works for
  that message though it is off in Tools, approvals still ask, and Memory stays off when it is off.
- An app with 20 tools or fewer loads them at once; a bigger one is searched with `tool_search`.
- What was deleted stays in the message by name, and the model is told.
- "/" is only the way in to Skills, and only as the first character.

## Consequences
- Messages keep one `data-references` part. The `data-meetings` parts of older ones are still read, without places.
- Naming a tool that is off, or an app's tools for the first time, changes the tool list: one prompt-cache miss (0014).
- A sent message with tokens is drawn on the system text view; one without stays SwiftUI's.
- People and projects are listed by the closest name everywhere, and by the most discussed only while nothing is typed.
