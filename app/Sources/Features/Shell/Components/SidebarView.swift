import Client
import SwiftUI
import UI

/// The sidebar: the header (mark, name, new chat), Search, the destinations, Recents, and Settings in its footer
/// (docs/design-system.md §7).
struct SidebarView: View {
    @Bindable var model: ShellViewModel
    let onRename: (SessionItem) -> Void
    let onDelete: (SessionItem) -> Void

    var body: some View {
        VStack(spacing: 0) {
            header
            if let settings = model.settings {
                SettingsSidebarView(model: settings) { model.closeSettings() }
            } else {
                destinations
                footer
            }
        }
        .background(Palette.sidebar)
    }

    private var destinations: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                button(Row(String(localized: "Search"), systemImage: "magnifyingglass") { KeyCaps(["⌘", "K"]) }) {
                    model.showSearch()
                }
                destination(.todos, String(localized: "To-dos"), "checklist")
                if model.capabilities.calendar { destination(.calendar, String(localized: "Upcoming"), "calendar") }
                destination(.knowledge, String(localized: "Knowledge"), "books.vertical")
                destination(.library, String(localized: "Gallery"), "photo.on.rectangle")
                destination(.dictations, String(localized: "Dictations"), "mic")
                recents
            }
            .padding(.horizontal, Spacing.small)
        }
        .scrollIndicators(.never)
        .scrollEdgeFade()
    }

    private var header: some View {
        HStack(spacing: Spacing.small) {
            AppMark()
            Text(model.appName).font(Typography.section)
            Spacer()
            IconButton("square.and.pencil", help: String(localized: "New chat (⌘N)")) { model.newChat() }
        }
        .padding(.leading, Spacing.large)
        .padding(.trailing, Spacing.small)
        .padding(.vertical, Spacing.small)
    }

    @ViewBuilder private var recents: some View {
        Text("Recents")
            .font(Typography.caption)
            .foregroundStyle(Palette.tertiaryText)
            .padding(.horizontal, Spacing.snug)
            .padding(.top, Spacing.medium)
            .padding(.bottom, Spacing.xSmall)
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
                .onAppear {
                    if item.id == model.history.last?.id { Task { await model.loadMoreHistory() } }
                }
        }
    }

    private var footer: some View {
        Button {
            model.openSettings()
        } label: {
            Row(String(localized: "Settings"), systemImage: "gearshape")
        }
        .buttonStyle(.plain)
        .padding(.horizontal, Spacing.small)
        .padding(.vertical, Spacing.small)
        .background(Palette.sidebar)
    }

    private func destination(_ destination: Destination, _ title: String, _ icon: String) -> some View {
        button(Row(title, systemImage: icon, isSelected: model.destination == destination)) {
            model.open(destination)
        }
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
