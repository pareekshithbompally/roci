import Client
import SwiftUI
import UI

/// A meeting's page (design-system §7, Meeting page): tabs, then failure and notice over the tab, the player, and ＋.
public struct MeetingView<Ask: View>: View {
    @Bindable var model: MeetingViewModel
    private let openSettings: (SettingsPane) -> Void
    private let onDelete: (SessionItem) -> Void
    private let onAsk: () -> Void
    private let ask: Ask
    @State private var renaming = false
    @State private var newTitle = ""

    /// `onAsk` starts the meeting's chat as Ask opens; `ask` is that chat's view.
    public init(
        model: MeetingViewModel, openSettings: @escaping (SettingsPane) -> Void,
        onDelete: @escaping (SessionItem) -> Void, onAsk: @escaping () -> Void, @ViewBuilder ask: () -> Ask
    ) {
        self.model = model
        self.openSettings = openSettings
        self.onDelete = onDelete
        self.onAsk = onAsk
        self.ask = ask()
    }

    public var body: some View {
        VStack(spacing: .zero) {
            VStack(spacing: .zero) {
                header
                tab.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            // The ＋ floats over the page, above the bottom bar, never over the player.
            .floatingPanels(
                MeetingCopy.add, glyph: .symbol("plus"), items: panels, open: $model.panel,
                closeLabel: MeetingCopy.close
            ) { panel in
                switch panel {
                case .ask: ask
                case .newTodo: TodoFormContent(model: model.todos)
                }
            }
            .onChange(of: model.panel) { _, panel in if panel == .ask { onAsk() } }
            .modifier(TodoDeleteConfirmation(model: model.todos))
            bottomBar
        }
        .measuresWidthClass()
        .navigationSubtitle(model.detail.map(MeetingCopy.subtitle) ?? "")
        .toolbar {
            ToolbarItem(placement: .principal) { tabPicker }
            ToolbarItem { moreMenu }
        }
        .alert(MeetingCopy.renameTitle, isPresented: $renaming) {
            TextField(MeetingCopy.renameTitle, text: $newTitle)
            Button(MeetingCopy.cancel, role: .cancel) {}
            Button(MeetingCopy.save) { Task { await model.rename(to: newTitle) } }
        }
        .task { await model.load() }
        .onDisappear { model.playback.pause() }
    }

    private var tabPicker: some View {
        Picker(selection: $model.tab) {
            Text(MeetingCopy.summary).tag(MeetingViewModel.Tab.summary)
            Text(MeetingCopy.transcript).tag(MeetingViewModel.Tab.transcript)
            Text(MeetingCopy.notes).tag(MeetingViewModel.Tab.notes)
            Text(MeetingCopy.todos(model.todos.openCount)).tag(MeetingViewModel.Tab.todos)
        } label: {
            EmptyView()
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }

    private var moreMenu: some View {
        Menu {
            Button(MeetingCopy.rename) {
                newTitle = model.detail?.title ?? ""
                renaming = true
            }
            Button(MeetingCopy.retranscribe) { Task { await model.run() } }
                .disabled(model.detail?.canRetranscribe != true)
            Divider()
            Button(MeetingCopy.delete, role: .destructive) {
                if let detail = model.detail { onDelete(.meeting(detail.row)) }
            }
        } label: {
            Label(MeetingCopy.more, systemImage: "ellipsis")
        }
        .help(MeetingCopy.more)
    }

    /// The last failed action and Rust's phase as one notice with its one action, in the page column, on every tab.
    @ViewBuilder private var header: some View {
        let notice = model.detail.flatMap { detail in
            MeetingCopy.notice(detail.phase, progress: model.progress).map { (detail.phase, $0.0, $0.1) }
        }
        // To-do failures show on the To-dos tab's own list; elsewhere here.
        let todoFailure = model.tab == .todos ? nil : model.todos.failure
        let liveStopped = model.recording != nil && !model.live.reason.isEmpty
        if model.failure != nil || todoFailure != nil || notice != nil || liveStopped {
            VStack(alignment: .leading, spacing: Spacing.small) {
                if let failure = model.failure { FailureNote(failure) }
                if let todoFailure { FailureNote(todoFailure) }
                if liveStopped {
                    Notice(
                        MeetingCopy.liveStopped, message: model.live.reason, systemImage: "waveform.slash",
                        tone: .warning)
                }
                if let (phase, title, message) = notice {
                    Notice(
                        title, message: message, systemImage: phase.systemImage, tone: tone(phase),
                        isWorking: phase == .transcribing || phase == .summarizing, action: noticeAction(phase)
                    )
                }
            }
            .pageColumn()
            .padding(.top, Spacing.large)
        }
    }

    @ViewBuilder private var tab: some View {
        switch model.tab {
        case .summary:
            if let summary = model.detail?.summary {
                DestinationPage {
                    SummaryTab(summary: summary, todos: model.todos) { model.tab = .todos }
                }
            } else {
                emptyOrLoading(MeetingCopy.noSummaryTitle, systemImage: "doc.text", message: MeetingCopy.noSummary)
            }
        case .transcript where model.recording != nil:
            // While it records: the live turns, and each side's words still being revised, faint.
            if model.live.turns.isEmpty && model.live.partial.isEmpty {
                EmptyState(MeetingCopy.listening, systemImage: "waveform", message: MeetingCopy.listeningMessage)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                DestinationPage {
                    TranscriptTab(
                        turns: model.live.turns, drafts: model.live.partial, playing: nil, canPlay: false,
                        onPlay: { _ in })
                }
            }
        case .transcript:
            if let turns = model.detail?.turns, !turns.isEmpty {
                DestinationPage {
                    TranscriptTab(
                        turns: turns, playing: model.playingTurn, canPlay: model.playback.duration > 0,
                        onPlay: model.play(fromMs:))
                }
            } else {
                emptyOrLoading(
                    MeetingCopy.noTranscriptTitle, systemImage: "text.bubble", message: MeetingCopy.noTranscript)
            }
        case .notes:
            if let detail = model.detail {
                NotesEditor(
                    text: detail.notes.text, formatting: detail.notes.formatting,
                    placeholder: MeetingCopy.notesPlaceholder
                ) { text, formatting in
                    Task { await model.saveNotes(text, formatting: formatting) }
                }
                .id(detail.id)
                .pageColumn()
                .padding(.vertical, Spacing.large)
            }
        case .todos:
            ColumnList(
                columns: TodoList.columns(showsOwner: true), width: .reading, phase: model.todos.phase,
                empty: TodoList.empty(meeting: true), noMatch: TodoList.noMatch, failure: model.todos.failure,
                paging: model.todos.phase.paging(hasMore: model.todos.hasMore) { Task { await model.todos.loadMore() } }
            ) {
                TodoList(model: model.todos)
            }
            .modifier(TodoKeys(model: model.todos))
        }
    }

    /// A tab with nothing yet: the system's empty view, centred; placeholders until the meeting has loaded.
    @ViewBuilder private func emptyOrLoading(_ title: String, systemImage: String, message: String) -> some View {
        if model.detail == nil {
            DestinationPage(isLoading: true) { EmptyView() }
        } else {
            EmptyState(title, systemImage: systemImage, message: message)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    /// The ＋ menu: Ask (the meeting's chat) and New To-do (filed under the meeting); Edit reuses the to-do panel.
    private var panels: [FloatingItem<MeetingViewModel.Panel>] {
        [
            FloatingItem(
                .ask, title: MeetingCopy.ask, glyph: .mark, barTitle: MeetingCopy.askTitle(model.title)),
            FloatingItem(
                .newTodo, title: MeetingCopy.newTodo, glyph: .symbol("checklist"),
                barTitle: model.todos.draft.isNew ? MeetingCopy.newTodo : MeetingCopy.editTodo),
        ]
    }

    private func noticeAction(_ phase: MeetingPhase) -> PageAction? {
        guard let action = model.noticeAction else { return nil }
        switch action {
        case .run:
            guard let step = model.detail?.nextStep else { return nil }
            return PageAction(MeetingCopy.run(step, failed: phase.isFailure)) { Task { await model.run() } }
        case .cancel: return PageAction(MeetingCopy.stop) { model.cancel() }
        case .setUpAI: return PageAction(MeetingCopy.setUpAI) { openSettings(.defaultModels) }
        }
    }

    private func tone(_ phase: MeetingPhase) -> StatusBadge.Tone {
        switch phase {
        case .failed: .failure
        case .transcribing, .summarizing: .active
        default: .warning
        }
    }

    /// The recorder while it records; then the player once there is a recording; a quiet line when its audio was removed.
    @ViewBuilder private var bottomBar: some View {
        if let recording = model.recording {
            RecorderBar(
                recorded: recording.recorded, since: recording.since, levels: model.levels,
                onPause: { Task { await model.pauseRecording() } },
                onResume: { Task { await model.resumeRecording() } },
                onStop: { Task { await model.stopRecording(saveForLater: false) } },
                onSaveForLater: { Task { await model.stopRecording(saveForLater: true) } })
        } else if let detail = model.detail, detail.phase != .recording {
            if detail.audioRemovedAt != nil {
                Text(MeetingCopy.audioRemoved)
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .pageColumn()
                    .padding(.vertical, Spacing.medium)
                    .overlay(alignment: .top) { Divider() }
            } else if !detail.recordings.isEmpty {
                AudioPlayerBar(model.playback)
            }
        }
    }
}

#Preview("Meeting", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Weekly standup") {
        MeetingView(
            model: MeetingViewModel(client: MockClient.demo(), id: "meeting-standup"), openSettings: { _ in },
            onDelete: { _ in }, onAsk: {}
        ) { EmptyView() }
    }
}
