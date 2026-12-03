import Client
import SwiftUI
import UI

/// The main window: the sidebar (mark, search, destinations, recents, settings) beside the selected screen.
public struct ShellView: View {
    @Bindable private var model: ShellViewModel
    @State private var renaming: SessionItem?
    @State private var newTitle = ""
    @State private var deleting: SessionItem?

    public init(model: ShellViewModel) {
        self.model = model
    }

    public var body: some View {
        NavigationSplitView {
            sidebar
                .navigationSplitViewColumnWidth(
                    min: Layout.sidebarMin, ideal: Layout.sidebarIdeal, max: Layout.sidebarMax
                )
                .toolbar {
                    ToolbarItem {
                        Button("New Chat", systemImage: "square.and.pencil") { model.newChat() }
                            .help("New chat (⌘N)")
                    }
                }
        } detail: {
            detail
                .background(Palette.page)
        }
        .tint(Palette.copper)
        .task { await model.start() }
        .sheet(isPresented: $model.isSearchPresented) {
            SearchView(model: SearchViewModel(client: model.client)) { destination in
                model.isSearchPresented = false
                model.open(destination)
            }
        }
        .alert(
            "Rename", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } }),
            presenting: renaming
        ) { item in
            TextField("Title", text: $newTitle)
            Button("Rename") { Task { await model.rename(item, to: newTitle) } }
            Button("Cancel", role: .cancel) {}
        }
        .confirmationDialog(
            deleteTitle, isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
            presenting: deleting
        ) { item in
            Button("Delete", role: .destructive) { Task { await model.delete(item) } }
        } message: { item in
            Text(deleteMessage(item))
        }
    }

    private var sidebar: some View {
        List(selection: $model.destination) {
            Section {
                Button {
                    model.newChat()
                } label: {
                    HStack(spacing: Spacing.small) {
                        AppMark()
                        Text(model.appName).font(Typography.heading)
                    }
                }
                .buttonStyle(.plain)
                Button {
                    model.showSearch()
                } label: {
                    HStack {
                        SidebarLabel(String(localized: "Search"), systemImage: "magnifyingglass")
                        Spacer()
                        KeyCaps(["⌘", "K"])
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                SidebarLabel(String(localized: "To-dos"), systemImage: "checklist").tag(Destination.todos)
                if model.capabilities.calendar {
                    SidebarLabel(String(localized: "Upcoming"), systemImage: "calendar").tag(Destination.calendar)
                }
                SidebarLabel(String(localized: "Knowledge"), systemImage: "books.vertical").tag(Destination.knowledge)
                SidebarLabel(String(localized: "Gallery"), systemImage: "photo.on.rectangle").tag(Destination.library)
                SidebarLabel(String(localized: "Dictations"), systemImage: "mic").tag(Destination.dictations)
            }
            Section("Recents") {
                if model.history.isEmpty, !model.isLoadingHistory {
                    Text("No recordings or chats yet")
                        .font(Typography.body)
                        .foregroundStyle(Palette.secondaryText)
                }
                ForEach(model.history) { item in
                    HistoryRow(item: item)
                        .tag(destination(of: item))
                        .contextMenu { menu(for: item) }
                        .onAppear {
                            if item.id == model.history.last?.id { Task { await model.loadMoreHistory() } }
                        }
                }
            }
        }
        .listStyle(.sidebar)
        .scrollContentBackground(.hidden)
        .background(Palette.sidebar)
        .safeAreaInset(edge: .bottom) {
            SettingsLink {
                SidebarLabel(String(localized: "Settings"), systemImage: "gearshape")
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .padding(.horizontal, Spacing.large)
            .padding(.vertical, Spacing.medium)
        }
    }

    @ViewBuilder private var detail: some View {
        switch model.destination {
        case .newChat, nil:
            chat(model.chatModel(for: .newChat)).id("new-chat")
        case .chat(let id):
            chat(model.chatModel(for: .chat(id: id))).id(id)
        case .meeting:
            ContentUnavailableView("Meeting", systemImage: "waveform", description: Text("This screen comes next."))
        case .todos:
            ContentUnavailableView("To-dos", systemImage: "checklist", description: Text("This screen comes next."))
        case .calendar:
            ContentUnavailableView("Upcoming", systemImage: "calendar", description: Text("This screen comes next."))
        case .knowledge:
            ContentUnavailableView(
                "Knowledge", systemImage: "books.vertical", description: Text("This screen comes next."))
        case .library:
            ContentUnavailableView(
                "Gallery", systemImage: "photo.on.rectangle", description: Text("This screen comes next."))
        case .dictations:
            ContentUnavailableView("Dictations", systemImage: "mic", description: Text("This screen comes next."))
        }
    }

    private func chat(_ chat: ChatViewModel) -> some View {
        ChatView(
            model: chat, appName: model.appName, showToolActivity: model.showToolActivity,
            recorder: model.recorder
        ) {
            Task { await model.toggleRecording() }
        }
    }

    @ViewBuilder private func menu(for item: SessionItem) -> some View {
        Button("Rename…") {
            newTitle = item.title
            renaming = item
        }
        Divider()
        Button("Delete…", role: .destructive) { deleting = item }
    }

    private func destination(of item: SessionItem) -> Destination {
        switch item {
        case .meeting(let meeting): .meeting(id: meeting.id)
        case .chat(let chat): .chat(id: chat.id)
        }
    }

    private var deleteTitle: String {
        if case .meeting = deleting {
            String(localized: "Delete this meeting?")
        } else {
            String(localized: "Delete this chat?")
        }
    }

    private func deleteMessage(_ item: SessionItem) -> String {
        switch item {
        case .meeting:
            String(
                localized:
                    "Its transcript, summary, notes, to-dos, reminders and recording are deleted. Chats about it are kept."
            )
        case .chat: String(localized: "The conversation is deleted.")
        }
    }
}
