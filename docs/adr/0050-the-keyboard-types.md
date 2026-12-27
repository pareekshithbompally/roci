# 0050. The iPhone's keyboard types

Status: accepted, 2026-12-27, changed the same day: one drawn surface, corrections and swiping. Changes what the keyboard of ADR 0046 and 0047 shows, not how it dictates.

## Context
The keyboard only dictated: a key to start, then space, delete and return. App Review's guideline 4.4.1 asks a keyboard to
type characters and to work without Full Access.

## Decision
- **Four rows of keys** in English order: letters, numbers and symbols. The line that starts a dictation is over them.
- **Typing needs nothing.** Without Full Access every key works; only dictating says that it needs it.
- **One view draws every key** (`KeySurface`, UIKit) and takes every finger, so a press redraws one key. A view for each key was
  slow. A letter is typed as its finger lifts or the next one lands, since it may become a swipe; the other keys act as it lands.
- **iOS's own sizes** (`KeyboardMetrics`), measured beside its keyboard in one field, for each width and iOS version. In some
  fields iOS adds 17 points above any other company's keyboard, which nothing can tell; there it is that much taller.
- **Touches by the sides aren't held back.** iOS waits to see whether they start a gesture of its own; the keyboard turns that off.
- **Corrections** weigh each tap against the keys near it and each word by how common it is after the one before (`TapReader`,
  `WordList`). What is typed is replaced only by a word likelier by a margin, wider when it is a word. Delete then offers it back.
- **A swipe** is read by how like its path is to each word's own, from key to key (`SwipeReader`).
- **English only**, from a list of 100,000 words in the keyboard. Nothing typed is stored or sent. A field that asks for no
  corrections gets none.
- **`KeyTyping` holds the rules** (capitals, shift, two spaces) without any iOS type, so they are tested. They live in `UI`: the
  keyboard has no backend, and the letters on the caps depend on them.
- **A dictation's words are typed as they are heard.** `LiveTyping` takes back only the characters that changed, and only while
  the text still ends with what it typed. Sent or edited meanwhile, the text is the user's: only words not typed yet follow.

## Consequences
- No emoji, accents, cursor on the space bar or other languages yet.
- How right the corrections and swipes are, and how fast, has not been measured on an iPhone.
- The keyboard still opens Roci through its own `UIApplication` where it can't listen by itself (ADR 0046).
