# Menu bar and HUD fixes (2026-12-15)

From the owner's check of the debug build. One phase, one build.

| # | Fix | Owner | Files |
|---|---|---|---|
| F1 | Speech Model lists downloaded models (on-device, Hex) and added cloud models that are ready; not Apple Speech | Rust `menu_bar.rs` | `crates/api/src/menu_bar.rs` |
| F2 | Recent Dictations submenu beside Recent Meetings; a meeting copies its full transcript (Markdown, the page's Copy Transcript), a dictation copies its text | Rust rows, Swift copy | `menu_bar.rs`, ffi, `MenuBar.swift`, `MenuBarEntry+Presentation.swift`, `MenuBarMenu.swift` |
| F3 | MCP status dot in colour: menus strip SwiftUI symbol colour, so the kit draws coloured dot images (the old tray's) | UI kit | `StatusItemIcon.swift`, `Palette.swift` |
| F4 | Menu bar icon's red dot while recording or dictating into other apps | macOS | `MacApp.swift` |
| F5 | HUD words stream one at a time: a pacer reveals words on a beat that quickens with backlog; words keyed by position, so a revised word changes in place | UI kit | `DictationHUD.swift`, `Motion.swift` |
| F6 | One accent: `Palette.copper` and `Palette.accent` were the same colour under two names; one name, `accent`. Ask uses only it: its glyph in accent when off, on the accent ground when on | UI kit | `Palette.swift`, every `Palette.copper` use, `PageDock.swift` |

Not code: Record Meeting in debug builds fails because an ad-hoc signature changes each build, so macOS keeps no microphone or audio grant for it.
