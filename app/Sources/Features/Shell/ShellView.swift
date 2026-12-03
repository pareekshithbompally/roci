import Client
import SwiftUI
import UI

/// The main window: a sidebar of destinations and history beside the selected screen.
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
                .navigationSplitViewColumnWidth(min: 220, ideal: 260, max: 360)
        } detail: {
            detail
        }
        .toolbar { recordButton }
        .task { await model.start() }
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
                Label("New Chat", systemImage: "square.and.pencil").tag(Destination.newChat)
                Label("To-dos", systemImage: "checklist").tag(Destination.todos)
                if model.capabilities.calendar {
                    Label("Upcoming", systemImage: "calendar").tag(Destination.calendar)
                }
                Label("Knowledge", systemImage: "books.vertical").tag(Destination.knowledge)
                Label("Library", systemImage: "photo.on.rectangle").tag(Destination.library)
                Label("Dictations", systemImage: "mic").tag(Destination.dictations)
            }
            Section("Recents") {
                if model.history.isEmpty, !model.isLoadingHistory {
                    Text("No recordings or chats yet")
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
    }

    @ViewBuilder private var detail: some View {
        switch model.destination {
        case .newChat, nil:
            ChatView(model: model.chatModel(for: .newChat), showToolActivity: model.showToolActivity)
                .id("new-chat")
        case .chat(let id):
            ChatView(model: model.chatModel(for: .chat(id: id)), showToolActivity: model.showToolActivity)
                .id(id)
        case .meeting(let id):
            ContentUnavailableView("Meeting", systemImage: "waveform", description: Text(id))
        case .todos:
            ContentUnavailableView("To-dos", systemImage: "checklist")
        case .calendar:
            ContentUnavailableView("Upcoming", systemImage: "calendar")
        case .knowledge:
            ContentUnavailableView("Knowledge", systemImage: "books.vertical")
        case .library:
            ContentUnavailableView("Library", systemImage: "photo.on.rectangle")
        case .dictations:
            ContentUnavailableView("Dictations", systemImage: "mic")
        }
    }

    @ToolbarContentBuilder private var recordButton: some ToolbarContent {
        ToolbarItem(placement: .primaryAction) {
            Button {
                Task { await model.toggleRecording() }
            } label: {
                if model.recorder.meetingId != nil {
                    Label("Stop Recording", systemImage: "stop.circle.fill")
                        .foregroundStyle(Palette.recording)
                } else {
                    Label("Record", systemImage: "record.circle")
                }
            }
            .help(model.recorder.meetingId != nil ? "Stop recording" : "Record a meeting")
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
