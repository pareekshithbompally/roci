# Investigation: abrupt loading and transitions (Settings, chats)

Date: 2026-12-05. Reported by the owner: opening Providers shows an "OpenAI-Compatible" section alone in the middle,
then the whole page jumps in; opening a chat "pops out". The question is smoothness, not speed: the data comes back fast
(local server probes answer in about 20 ms).

## Root cause, in one line

Every screen draws its first frame **before its data exists**, with the empty or default state looking like real
content. When the data arrives, the layout changes in one frame with no transition, or, in chat, with the wrong one.
Nothing separates "not loaded yet" from "loaded".

## Findings

| # | Where | What happens | Why |
|---|---|---|---|
| F1 | Chat open (`ChatView.swift:31,43`, `ChatViewModel.swift:85,290`) | An existing chat first shows the **landing page** (glow, greeting, centred composer). Then the composer springs to the bottom and the messages appear. | `isLanding = turns.isEmpty && !isLoading`. `start()` first awaits `loadModels()` (two backend calls), and only then does `load(id)` set `isLoading`. Until then the chat looks new. The `isLanding` change runs `Motion.emphasized`, the glide meant for sending the first message, so opening a chat plays it. |
| F2 | Chat identity (`ShellView.swift:83-85`) | First open of each chat shows the F1 flash; later opens don't. | `ChatViewModel` is cached in `chats[id]` after the first open, but the view is `.id(id)`. Its first open always starts empty. |
| F3 | Providers first frame (`ProvidersSettingsView.swift`, `SettingsSection.swift`) | The "Cloud" title and footer around an **empty card** (0-height, outlined), then "OpenAI-Compatible" holding only the Rescan row. Then every row appears at once. | The model starts with `ProviderSettings()` (empty), and `SettingsSection` draws its card even with no rows. The cloud catalog is static, yet it arrives only with the server scan in one call (`list_provider_settings(scan: true)`), so nothing shows until the scan ends. |
| F4 | All panes re-open empty (`ShellViewModel.swift:128-138`) | Each time Settings is opened, every pane starts from defaults again. | `closeSettings()` sets `settings = nil`, so a new `SettingsViewModel` (and every pane model) is made on each open. Nothing is kept or loaded ahead. |
| F5 | General, Default Models, Notifications (`*ViewModel.swift`) | The first frame shows **default** values (switches, pickers); they flip to the saved values a moment later. Default Models' pickers start with no choices, then fill. | View models start from Swift defaults and load in `.task` after the view is on screen. A default that differs from the saved value is drawn, then changed. |
| F6 | Pane switches (`ShellView.swift:47`) | Changing pane swaps the whole detail with no transition. | `.id(model.settings?.pane)` rebuilds the `NavigationStack`. The new pane then hits F3 or F5. |
| F7 | Data arriving | Rows and sections appear or vanish in one frame. | No `withAnimation` or `.transition` on any load. `.motion` is used in only 3 places (search overlay, chat landing, progress ring). `PlaceholderRows` exists but is used only in the sidebar's paging. |
| F8 | Sidebar first frame (`SidebarView.swift:60-81`) | Mostly fine: history placeholders show while loading. | It does track `isLoadingHistory`: the one place that separates loading from empty. |

F1–F7 are one pattern: `@State`/`@Observable` defaults rendered as if real, a `.task` load after mount, and no loaded
state. It is endemic to every pane and the chat, not one bug.

## Fix (done 2026-12-05, one sweep at the shared layer; rule in docs/design-system.md §6)

1. **Never draw unknown data as real.** Each view model gets a load phase (`loading`, `loaded`, `failed`). A pane shows
   its header at once and its sections only once loaded. While loading it shows nothing below the header, or redacted
   rows of the right shape for lists. Then it fades in once (`Motion.standard`, opacity). Reduce Motion makes it instant.
2. **Load before showing where it is cheap.** Keep `SettingsViewModel` while the app runs instead of rebuilding it on
   every open, and start loading the panes when Settings opens. Going back to a pane then shows its last values at once
   and refreshes quietly.
3. **Split Providers.** The catalog rows and saved rows come from Rust at once (`list_provider_settings(scan: false)`,
   no probing). The server section then refreshes from the scan, with placeholder rows while it is unknown.
   `SettingsSection` draws no card when it has no rows.
4. **Chat open is not a landing.** `isLanding` becomes true only for a new chat (`sessionId == nil`). An existing chat
   shows its conversation frame from the first frame (placeholder turns while loading, then a fade-in). Its messages load
   before the model menu, and in parallel with it. The composer glide plays only on sending a first message.
5. **Animate data, not identity.** Pane changes crossfade (`.transition(.opacity)` with `Motion.standard`). Rows added or
   removed (a model added, a server found) animate with `withAnimation(Motion.standard)`.
6. **Guard it.** One snapshot per pane in its loading state. One view-model test that an existing chat never reports
   `isLanding`.
