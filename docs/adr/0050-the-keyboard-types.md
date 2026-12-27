# 0050. The iPhone's keyboard types

Status: accepted, 2026-12-27. Changes what the keyboard of ADR 0046 and 0047 shows, not how it dictates.

## Context
The keyboard only dictated: a key to start, then space, delete and return. App Review's guideline 4.4.1 asks a keyboard to
type characters and to work without Full Access.

## Decision
- **Four rows of keys** in English order: letters, numbers and symbols. The line that starts a dictation is over them.
- **Typing needs nothing.** Without Full Access every key works; only dictating says that it needs it.
- **Keys act as the finger lands**, on a `UIButton` under each cap. A SwiftUI button acts as it lifts, and two quick thumbs then
  come out in the wrong order.
- **`KeyTyping` holds the rules** (capitals, shift, two spaces) without any iOS type, so they are tested. They live in `UI`: the
  keyboard has no backend, and the letters on the caps depend on them.
- **A dictation's words are typed as they are heard.** `LiveTyping` takes back only the characters that changed, and only while
  the text still ends with what it typed. Sent or edited meanwhile, the text is the user's: only words not typed yet follow.

## Consequences
- No autocorrect, suggestions, swiping, emoji or other layouts yet.
- The keyboard still opens Roci through its own `UIApplication` where it can't listen by itself (ADR 0046).
