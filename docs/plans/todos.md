# Plan: To-dos screen, connected end to end

Status: approved 2026-12-09. Mocks: `docs/plans/todos-mock.html`, `docs/plans/screens-mock.html` (all sidebar screens).

## Decisions (approved)
- Create is the ＋ floating button; the form opens as its corner panel; Edit reuses it. Header = count + ⋯ only.
  The per-screen rule and table live in `docs/design-system.md` §7.
- Clicking a to-do opens it in place (as Dictations): Due, Remind me, Edit, Delete.
- Reminders is two-way for title, due (date and time) and done. Whichever side changed a field since they last
  agreed wins it; when both changed, the app wins.
- Due is stored one way: `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`, local. Old values that can't be read stay in the row
  and read as no date (nothing is thrown away by the app). A date the user sets in Reminders, or in the form, replaces
  such text: that is the user's own edit.
- Lists: Rust owns the rules (search words, Show, sections, order, open/done counts); Swift gets each to-do's section
  and typed due and repeats none of them.
- Meeting to-dos (AI action items) use the same table, writes and event, so the Meeting screen only reuses them.

## What already exists
- Rust: the `todos` table, `core::meetings::todos` (list, get, save, complete, delete), reminders (schedule, status),
  the Reminders sync planner (`core::integrations::reminders`), chat's `suggest_todo` + approvals, and a summary's AI
  action items written into the same table (`source = 'ai'`, replaced when the summary is redone).
- FFI + Swift `BackendClient`: `listTodos`, `listMeetingTodos`, `getTodos`, `saveTodo`, `setTodoCompleted`,
  `deleteTodo`, `scheduleTodoReminder`, `syncReminders`; `MockClient` too.
- Mac: `RemindersSync` (EventKit) runs Rust's plan, today only when a meeting changes or the setting changes.
- UI kit: `ListPage`, `ListColumns`/`ColumnRow`, `PageGroup`, `PhasedList`, `ListNote`, `FloatingAction`, `FormSheet`.
- Shell: `.todos` is an `EmptyState` placeholder.

## Gaps (why it is not "connected" yet)
1. A to-do with no meeting fires no event. The list does not refresh, and Reminders does not sync, when it changes.
2. `due_date` is a free string (loose formats from the AI and old app). Every reader guesses.
3. Reminders gets an all-day date only and only completion comes back.
4. Search, filters and ordering would happen in Swift over one page of 200; they belong in Rust.

## Rust (small, clean)
- `Event::TodosChanged { todo_ids }`: emitted by every to-do write: save, complete, delete, a summary's AI items,
  a chat approval, a Reminders pull. `MeetingUpdated` stays as well for meeting to-dos.
- One due format, owned by Rust: `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM` (local time). `save_todo` and the summary writer
  normalise to it; a migration rewrites old rows it can read and clears what it cannot.
- `list_todos(query, show, limit, offset)`: every word matches text, meeting title or owner; `show` = all / open /
  today / overdue / completed; ordered open by due (overdue, today, upcoming, no date), then completed. Returns the
  open and done counts.
- Meeting to-dos (for the Meeting screen later): `list_meeting_todos` and the same write calls; nothing new.

## Reminders payload (approved)
| Field | App → Reminders | Reminders → App |
|---|---|---|
| Title | to-do text | yes |
| Due | date, plus time when set | yes |
| Done | yes | yes (already) |
| Notes | meeting title, on create | no |
| URL | `<scheme>://todo/<id>`, the link | key, never changed |
| Delete | app delete removes reminder | deleted in Reminders: not re-created, to-do kept (as now) |
Sync runs on `TodosChanged`, on the setting turning on, and when the Reminders database changes.

## Swift
- `Features/Todos/`: `TodosView`, `TodosViewModel`, `TodosCopy`, `Components/TodoForm.swift` (the one form), and
  `Components/TodoRowCells.swift` (the columns a to-do row fills; reused by the Meeting screen's tab).
- List: `ListPage` header with "N open · N done" and the ⋯ Show filter only; columns To-do / Due / Meeting / Reminder;
  sections Overdue (red), Today, Upcoming, No date, Completed; search in the toolbar; paging.
- Row: a check circle as the glyph; click opens in place with Due, Remind me (In 1 hour, In 3 hours, Tomorrow 9:00,
  On due date, Custom…), Edit, Delete. Keys: ↑↓, Space ticks, Return opens, Delete asks first.
- Changes show at once and roll back if the save fails. The list reloads on `TodosChanged`.
- Create: the ＋ floating button opens the form as its corner panel (kit `floatingPanel`): bar "New To-do" + ⌄
  (Esc), Add at the bottom (Return). Edit opens the same form in the same panel, titled "Edit To-do", Save.
- Form: native grouped `Form`: Title; Date and Time switches with pickers; Meeting picker (searchable, newest
  first, None). iPhone later: the same view full screen in a `NavigationStack` (✕/✓).
- Kit additions (only if missing): `CheckCircle` (the tick glyph). Nothing else custom in the feature.
- Actions follow design-system §7. Same change on Knowledge: "Add files" moves from the header to its floating button.

## Phases
1. **Rust + Reminders** (built 2026-12-09; live check with Reminders.app pending): `TodoDue` and the one due format (save, AI items, chat, migration v20);
   `Event::TodosChanged` from every to-do write; Reminders two-way for title, due, done via an agreed snapshot per
   to-do; FFI `DueDay` → `TodoDue` (optional time); Swift `RemindersSync` writes and reads the time; sync on
   `TodosChanged`. Rust tests for each.
   Audit (2026-12-09) fixed: a pull no longer cancels a waiting push; syncs run one at a time; pulled fields are
   saved under the same lock as the read; deleting a meeting announces its to-dos.
2. **List API** (built 2026-12-09): `list_todos(query, show, limit, offset)` in Rust with counts and sections; typed
   due on `TodoItem`/`TodoInput`.
3. **To-dos screen** (built 2026-12-09; Custom… reminder time and meeting search still to do): list, in-place row, ＋ corner panel form, reminders menu; VM tests and previews.
4. **Knowledge** (done 2026-12-09): "Add files" moves to its ＋ floating button. All list screens: count as the
   window subtitle, filters as the toolbar filter menu, copper floating button (design-system §7).

## Done when
- To-dos lists real data, ticks, adds, edits, deletes, sets reminders; a chat-approved to-do appears without reload.
- With Reminders on: add, edit, tick or delete on either side shows on the other within a couple of seconds.
- Rust tests: due normalising, list query/show/order, `TodosChanged` emitted per write, the payload diff.
- VM tests and previews per `docs/testing.md`; one build at the end; commit by path.

## Stop rules
- At most 2 fix attempts per item, then mark it blocked. No unlisted refactors. No git beyond status/diff.
