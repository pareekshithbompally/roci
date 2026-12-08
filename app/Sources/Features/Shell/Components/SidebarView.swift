import Client
import SwiftUI
import UI

/// The sidebar, as the old app laid it out: the mark and Search (or Back to App in Settings) fixed at the top, the
/// destinations and Recents (or the settings panes) scrolling between, paged as they scroll, and Settings fixed at
/// the foot (docs/design-system.md §7). New Chat and the sidebar toggle sit in the window's toolbar above it.
struct SidebarView: View {
    @Bindable var model: ShellViewModel
    let onRename: (SessionItem) -> Void
    let onDelete: (SessionItem) -> Void

    var body: some View {
        Group {
            if let settings = model.settings {
                PinnedScrollColumn {
                    markRow
                    shortcutRow(String(localized: "Back to App"), systemImage: "chevron.left", .leaveSettings) {
                        model.closeSettings()
                    }
                    .keyboardShortcut(AppShortcut.leaveSettings.keyboardShortcut)
                } content: {
                    SettingsSidebarView(model: settings)
                }
            } else {
                PinnedScrollColumn(paging: paging) {
                    markRow
                    shortcutRow(String(localized: "Search"), systemImage: "magnifyingglass", .search) {
                        model.showSearch()
                    }
                } content: {
                    destinations
                    recents
                } footer: {
                    button(Row(String(localized: "Settings"), systemImage: "gearshape")) { model.openSettings() }
                        .padding(.vertical, Spacing.small)
                }
            }
        }
        .padding(.horizontal, Spacing.small)
        .background(Palette.sidebar)
    }

    /// The app's mark and name; a new chat, as the pen is.
    private var markRow: some View {
        button(Row(model.appName, glyph: .mark).fontWeight(Typography.strongWeight)) { model.newChat() }
            .accessibilityLabel(Text("New chat in \(model.appName)"))
    }

    @ViewBuilder private var destinations: some View {
        destination(.todos, String(localized: "To-dos"), "checklist")
        if model.capabilities.calendar { destination(.calendar, String(localized: "Upcoming"), "calendar") }
        destination(.knowledge, String(localized: "Knowledge"), "books.vertical")
        destination(.library, String(localized: "Gallery"), "photo.on.rectangle")
        destination(.dictations, String(localized: "Dictations"), "mic")
    }

    @ViewBuilder private var recents: some View {
        SidebarSectionLabel(String(localized: "Recents"))
        if model.history.isEmpty, !model.isLoadingHistory {
            Text("No recordings or chats yet")
                .font(Typography.body)
                .foregroundStyle(Palette.secondaryText)
                .padding(.horizontal, Spacing.snug)
        }
        ForEach(model.history) { item in
            button(HistoryRow(item: item, isSelected: model.isOpen(item))) { model.open(destination(of: item)) }
                .contextMenu {
                    Button("Rename…") { onRename(item) }
                    Divider()
                    Button("Delete…", role: .destructive) { onDelete(item) }
                }
        }
    }

    /// Recents load page by page as they scroll; placeholder rows stand under the list while a page loads, and in
    /// place of it while the first one does.
    private var paging: Paging {
        Paging(
            hasMore: model.hasMoreHistory,
            isLoading: model.isLoadingMoreHistory || (model.history.isEmpty && model.isLoadingHistory)
        ) {
            Task { await model.loadMoreHistory() }
        }
    }

    private func destination(_ destination: Destination, _ title: String, _ icon: String) -> some View {
        button(Row(title, systemImage: icon, isSelected: model.destination == destination)) {
            model.open(destination)
        }
    }

    /// A row with its shortcut's keys at the end.
    private func shortcutRow(
        _ title: String, systemImage: String, _ shortcut: AppShortcut, action: @escaping () -> Void
    ) -> some View {
        button(Row(title, systemImage: systemImage) { KeyCaps(shortcut.keyCaps) }, action: action)
    }

    private func button(_ label: some View, action: @escaping () -> Void) -> some View {
        Button(action: action) { label }.buttonStyle(.plain)
    }

    private func destination(of item: SessionItem) -> Destination {
        switch item {
        case .meeting(let meeting): .meeting(id: meeting.id)
        case .chat(let chat): .chat(id: chat.id)
        }
    }
}
