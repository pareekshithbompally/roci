# Plan: Calendar integration, finished (the Upcoming screen and what feeds it)

Status: approved and built, 2026-12-10 (see Built, at the end). Mock: `docs/plans/calendar-mock.html`. Parity rows: P010, P401–P429, P620–P621.

## What already exists (works today)
- **Mac, EventKit** (`macos/Platform/Calendar`):
  - one shared store, read off the main thread;
  - access status and the access request;
  - events with title, times, all-day, cancelled, free, calendar name and colour, location, notes, URL, organizer
    and attendees (P620);
  - change notifications on store change, new day, clock or time zone change, and wake, with remote accounts
    refreshed (P621).
- **Rust**:
  - `CalendarSource` and `list_calendar_events(start, end)`, with each event's call link and provider filled in
    (`call_links`);
  - the `CalendarChanged` event;
  - meeting reminders from macOS notifications, with Record, Join & record and Not now (P425, P426), and their lead
    time (1, 2, 5 or 10 minutes);
  - call detection reading the calendar (P428);
  - recording from an event, which keeps its title, attendees, times and call link (`calendar_meta`, P427), and the
    summary names speakers from those attendees (P330).
- **Settings › Integrations**: the Calendar switch and its access request.
- **Swift**: `listCalendarEvents`, `reportCalendarChanged`, `startRecording(calendarEvent:)`, and the `.calendar`
  destination. The screen itself is a placeholder ("This screen comes next.").

## Gaps
1. **No Upcoming screen**: no week grid, event popover, navigation or empty states (P401–P423).
2. **Nothing links an occurrence to its recorded meeting.** A recurring event's occurrences share one id. The old app
   matched `id@start` and took the newest meeting (P424). Rust has no such lookup, so the recorded mark (P410) and
   Open meeting (P417) can't work.
3. **Display rules no one owns yet**:
   - hide cancelled events (P411);
   - invitees without those who declined, first 5 then +N (P418);
   - notes cleaned of URLs, HTML and Meet/Teams boilerplate (P419);
   - when Record or Join & Record is offered: from the reminder lead time until the end, not while recording, not
     once recorded (P416).

   These are rules, so they belong in Rust.
4. **The sidebar shows Upcoming whenever the Mac can read calendars**, not only while the Calendar integration is on
   (P010).

## Rust (owns every rule)
- `api::calendar`:
  - `list_upcoming(start, end) -> UpcomingWeek { events: [UpcomingEvent], calendars: [CalendarInfo] }`. Cancelled
    events are dropped; events come sorted by start.
  - `UpcomingEvent { event, occurrence_key, meeting_id: Option, invitees: [String], extra_invitees: u32, notes:
    Option<String>, action: Option<RecordAction> }`, where `RecordAction` is `Record` or `JoinAndRecord`.
  - The action is worked out at read time, from now, the reminder lead time, the recorder state and the meeting found.
    A timer re-reads the week at the next change (a window opening or an event ending), so the button appears on time.
- `core::meetings`: `find_meetings_for_occurrences(conn, keys) -> map key → newest meeting id`. One query on
  `calendar_event_id` plus the scheduled start in `calendar_meta`.
- `core::integrations::calendar`:
  - `clean_event_notes(notes, meeting_url)`: the old rules, with one table-driven test;
  - `list_invitees(event) -> (shown, more)`.
- `calendar_enabled` (integration on, and the Mac can read calendars) joins what the shell reads, so the sidebar
  follows the Calendar switch.
- Events: `CalendarChanged`, plus `RecordingStarted`, `RecordingStopped` and `MeetingDeleted` (existing) re-read the
  week.

## Swift
- `Features/Calendar/`: `CalendarView`, `CalendarViewModel`, `CalendarCopy`, `Components/EventPopover`.
- Toolbar (design-system §7):
  - title "Upcoming", with the week's range as subtitle ("7 – 13 Dec 2026");
  - ‹ Today › in a control group; Today only once you've moved away from today (P402, P403);
  - clicking the subtitle area opens a graphical date picker in a popover (P402);
  - the filter menu offers Calendars, one switch per calendar (session only, like Mail's filters);
  - no floating button.
- Body: the kit's new `WeekGrid`:
  - week number (W50, the system's first weekday), day headers, today's date in a red circle (P405);
  - an all-day strip only when there are all-day events (P406);
  - hour labels and lines, and a red now line: dim across the week, solid on today (P407);
  - opens scrolled to the current hour minus 1 (P408);
  - event blocks in their calendar's colour, with title and time; overlapping events side by side (P409); a recorded
    mark (link symbol) when recorded (P410);
  - one day on a compact width (iPhone later).
- Event popover (native `.popover` built from kit pieces):
  - title and when (P414);
  - the call row, with the provider or "No call link", and Join (P415);
  - Record or Join & Record, from Rust's `action` (P416); Open Meeting ↗ when recorded (P417);
  - invitees (P418);
  - the calendar name with its colour dot, and the cleaned notes (P419);
  - a failure note when recording fails (P420).
- States, using the kit's `ListNote` and `EmptyState`:
  - Calendar integration off: "Calendar integration is off", with Open Settings (P421);
  - access denied: "Calendar access is off", with Open System Settings (P422);
  - read failed: "Couldn't read your calendar", with Try Again (P423).
- Loading keeps the previous week on screen until the next arrives, so it never flashes blank (P412). Changes reload
  it live (P413). It follows today across midnight and wake unless you picked a day (P404).
- Kit additions: `WeekGrid` with its event blocks (a feature never draws its own grid), and an `EventPopover` layout
  from `FactsPanel`-style rows.

## Not in this plan
- The meeting page's calendar line (P076): the meetings session's work.
- The onboarding permission step (P273).
- Search events: the screens mock shows a search field, but design-system §7 lists none for Upcoming and the old app
  had none. Decision 3 below.

## Decisions to approve
| # | Question | Recommendation |
|---|---|---|
| 1 | Sidebar Upcoming | Shown only while the Calendar integration is on (the old app's rule) |
| 2 | Calendars filter | Session only, not saved (Mail's filters aren't saved either) |
| 3 | Search events | None in v1 |
| 4 | Week | Mon–Sun by the system's first weekday, 7 days; weekends kept (the old app showed the whole week) |
| 5 | Record from popover | Rust decides when it's offered; a failure shows in the popover, not as a toast |

## Order
1. Rust: occurrence → meeting lookup, notes and invitee rules, `list_upcoming` with the record action, `calendar_enabled`,
   and their tests.
2. FFI, `BackendClient`, `MockClient` (a demo week).
3. Kit: `WeekGrid`, `EventBlock`, the popover layout, each with its previews.
4. Feature: `CalendarView` and its view model; shell wiring; P404's day roll-over.
5. One build, the tests, snapshots light and dark, regular and compact.

## Built (2026-12-10)
- **Rust core** (`integrations::calendar`): `occurrence_key` (one definition; reminders use it too),
  `read_record_action`, `find_next_change_at`, `list_invitees`, `clean_event_notes` (one regex, the house
  `LazyLock<Option<Regex>>` pattern) and `find_recorded_meetings`. Each has a table test.
- **Rust API**: `list_upcoming` (`api::calendar`) applies every rule. The bridge's raw `list_calendar_events` call is
  replaced by it; nothing else used it.
- **Detected calls** (the Hex feature): core's Core Audio detection already sent `CallDetected`, but nothing showed it.
  - `api::call_offers` now posts the notification (Record, Not now) through the native `UserNotifications` bridge,
    and withdraws it on `CallOfferWithdrawn`.
  - Record records the calendar meeting the call belongs to, through the reminders worker's
    `find_event_for_call` (with its attendees), else a plain recording titled as the offer.
  - Settings › Notifications › Detected calls mutes it.
- **Events, no polling**:
  - EventKit's change, new day, clock and wake notifications → `reportCalendarChanged` → `CalendarChanged`;
  - recording started and stopped, and meeting deleted;
  - the Calendar switch and the notification settings.
  Rust's `next_change_at` gives one scheduled wake for the moment an offer opens or closes; the now line is
  `TimelineView(.everyMinute)`.
- **Kit**:
  - `WeekGrid` with `EventBlock`, built on Foundation's `Calendar` (week number, first weekday) and
    `Date.FormatStyle` (locale hours and days);
  - `EmptyState` gains an optional action (the system's `ContentUnavailableView` actions slot);
  - tokens `Palette.today` (`NSColor.systemRed`), `Palette.calendar(_:)`, the event fill strengths, and
    `Layout.week*`.
- **Feature**: `CalendarView`, `CalendarViewModel`, `EventPopover`.
  - Toolbar: ‹ Today › control group, a graphical `DatePicker` in a popover, and a Calendars menu of native toggles.
  - The sidebar shows Upcoming only while the Calendar integration is on.
- **Changes from the plan**:
  - The date picker opens from a toolbar button: a window subtitle isn't clickable on macOS.
  - A recording that fails to start uses the shell's one failure notice, not a popover note.
  - The Calendars menu lists the calendars with events in the span shown.
