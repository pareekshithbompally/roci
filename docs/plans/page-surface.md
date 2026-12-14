# Page surface: one API every screen declares itself through

Status: spec, 2026-12-14. Replaces the per-page chrome of docs/plans/page-dock.md (dock, pane toggle, find bar,
floating button, corner panels, per-screen toolbars).

## Why

Every screen in the detail is a surface of the same window, yet each draws its own chrome: six write their toolbars,
the bottom has three systems (`pageDock`, the floating button and its corner panels, chat's composer), the side pane
has two owners, search lives in the toolbar on some screens and in a find bar on others. Each fix lands page by page.

## The contract

A screen describes its chrome as **data**; the kit draws it, the same way on every screen, as `navigationTitle`,
`toolbar` and `inspector` do for the system's own chrome. New chrome later is a new field here and one place that draws
it; every screen gets it by declaring it.

```swift
Body()                                   // DestinationPage, ListPage, GridPage, chat
    .pageSurface(surface) { id in … }    // the one drawer; `id` is the SurfaceAction the person chose
```

| Field | What it is | Drawn as |
|---|---|---|
| `subtitle` | the page's second line ("Mon, 14 Dec · 30 min", "101 files") | the window subtitle |
| `tabs` | the page's views and the one shown | the segmented control, centred |
| `actions` | the page's own actions: buttons, toggles, menus (⋯, a list's filters) | one toolbar group, one capsule |
| `search` | `.field(prompt)` for a list, `.find(prompt)` for a document | the system search field, or the find bar under the toolbar |
| `dock` | `audio` (a meeting's player or pill), `actions` (＋), `ask` | the one glass capsule at the bottom; the Format tools join it while notes are written |
| `pane` | what the side pane can hold here (`.ask`, `.form`) | the toolbar's trailing toggle; the shell draws the pane |

- **Data only:** enums, ids, strings, `Equatable`. Never views or closures in the surface: SwiftUI compares it and
  draws once per change (the loops measured on 2026-12-14 came from values it could not settle).
- **One way back:** every action, tab and toggle is a `SurfaceAction.ID`; the screen's one handler acts on it.
- **One pane owner:** `SidePane` (an observable the shell owns, in the environment) holds what is open; a screen asks
  it to open its `.ask` or `.form`; the shell draws the pane on the split view (the placement measured fault-free).
- **One bottom:** the dock on every surface that has one; the floating button and corner panels are deleted. Chat keeps
  its composer (it declares no dock).
- **Rules in code, not docs:** the toolbar group, the trailing pane toggle, the dock's height (`Control.small` rows),
  its place and the content running under it are drawn by the kit; a screen cannot get them wrong.

## Screens

| Screen | Declares |
|---|---|
| Chat | `actions` (⋯ chat actions) · composer stays its own |
| Meeting | `subtitle`, `tabs`, `actions` (⋯), `search .find`, `dock` (audio, ＋ on To-dos, ask), `pane` (.ask, .form) |
| Knowledge file | `actions` (open, pictures, folder, delete), `dock` (ask), `pane` (.ask) |
| Knowledge | `subtitle`, `actions` (filters), `search .field`, `dock` (＋ Add files) |
| To-dos | `subtitle`, `actions` (filters), `search .field`, `dock` (＋ New To-do), `pane` (.form) |
| Dictations | `subtitle`, `actions` (filters), `search .field` |
| Gallery, image | `subtitle`, `tabs` / `actions` |
| Upcoming | `subtitle`, `actions` |

## Phases

**P1 · Core** (kit and shell, no screen moved) — done 2026-12-14, measured in the hidden probe
- [x] `PageSurface`, `SurfaceAction`, `SurfaceDock`, `SurfacePane`, `SurfaceEvent` value types (UI)
- [x] `.pageSurface(_:query:perform:)`: subtitle, tabs, the action group, search (field or find bar), dock, pane toggle
- [x] `SidePane` observable; the shell owns and injects it
- [x] reuses `PageDock`, `FindBar`, `MeetingDock`, the pane host and its toggle; `ListFilterMenu` gives way to menu
  sections in P3 (it holds a binding, which surface data can't)
- Measured: tabs centred; ⋯ 🔍 then the pane toggle last; the find bar under the toolbar; the pane's row only while
  it is open; Ask and ✕ open and close it; every dock row `Control.small` high, 20 pt above the window bottom.
- Found and fixed on the way: `.menuIndicator(.hidden)` removes a menu from a macOS 26 toolbar; a closed inspector
  left its toolbar items showing.
- Known: SwiftUI logs "Geometry action is cycling" for a bare `Slider` (the player's scrubber) on its own; the system
  control's, not ours. The proof's pass rule allows exactly that message.

**P2 · Document pages:** meeting and Knowledge file declare surfaces — done 2026-12-14, measured in the real shell
- [x] their toolbars, `pageDock`, `sidePaneToggle`, `panel`, `isPaneOpen`/`hasPane`/`isAskingDocument`,
  `onFormOpen` and the meeting's find wiring deleted; surface actions carry an `IconButton` tone
- [x] `SidePane` the one pane owner: the shell resets it as it navigates (before anything draws; a form closes, Ask
  stays), pages offer as they appear, only the pane host reads it (the shell never redraws for it)
- Measured: no navigation loop; meeting ⋯ 🔍 toggle; Ask; ＋ opens the form; the form closes on another meeting; the
  file's buttons, Ask and rail. Open: one scroll-geometry message when chat appears as an open pane collapses (an
  inspector collapse relays out the split view twice in a frame; an outside resize is clean) — re-measured in P4

**P3 · List pages and the rest:** Knowledge, To-dos, Dictations, Gallery, image, Upcoming, chat's ⋯ — done
- [x] every screen declares its surface; `FloatingAction`, `FloatingPanels`, `FloatingItem`, `TodoFormPanel`,
  `listChrome`, `ListFilter`, `ListFilterMenu` and the floating tokens deleted; To-dos' form in the side pane
- [x] added to the API as needed, once: filters as data (`SurfaceFilter`), an `IconButton` tone on actions, an
  accessory slot for controls data can't describe (share link, ‹ Today ›, date picker, a menu built as a view), the
  form-to-pane sync (`formPane`), ids for enum choices (`surfaceID`)

**P4 · Proof** — measured 2026-12-14 in the real shell (13 screens and states)
- Every screen's toolbar, dock and pane as declared; ⋯/filters, 🔍 or the search field, the pane toggle on whatever
  opened the pane (read from the toggle's value); the form and Ask in the pane; no navigation loop.
- Fixed on the way: a toolbar item redraws only with the view declaring the toolbar, so the drawer reads the pane in
  its body and hands the toggle its state.
- Open: one SwiftUI scroll-geometry message when chat appears as an open pane collapses (not with an outside resize).
- [ ] hidden harness (the real shell on mock data) opens every screen and records, per screen: the toolbar items and
  their order, the dock's height and bottom offset, whether content reaches the window's bottom, the pane's placement,
  and SwiftUI's fault log
- [ ] pass: identical dock geometry everywhere it shows; content under it; one toolbar group; zero faults
- [ ] one app build; captures of every screen

Each phase: impl-phase checklist before code, the owner's go before each build, the diff read in full after.
