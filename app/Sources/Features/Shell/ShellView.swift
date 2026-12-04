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
            SidebarView(
                model: model,
                onRename: { item in
                    newTitle = item.title
                    renaming = item
                },
                onDelete: { deleting = $0 }
            )
            .navigationSplitViewColumnWidth(min: Layout.sidebarMin, ideal: Layout.sidebarIdeal, max: Layout.sidebarMax)
        } detail: {
            Group {
                if let settings = model.settings {
                    SettingsPaneView(model: settings)
                } else {
                    detail
                }
            }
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

    @ViewBuilder private var detail: some View {
        switch model.destination {
        case .newChat, nil:
            chat(model.chatModel(for: .newChat)).id("new-chat")
        case .chat(let id):
            chat(model.chatModel(for: .chat(id: id))).id(id)
        case .meeting:
            ContentUnavailableView(
                "Meeting", systemImage: SessionSymbol.meeting, description: Text("This screen comes next."))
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
