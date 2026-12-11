import AppKit
import Client
import SwiftUI
import UI

/// A meeting's page (design-system §7, Meeting page): every tab in Summary's frame, notices first; the player; ＋.
public struct MeetingView<Ask: View>: View {
    @Bindable var model: MeetingViewModel
    private let openSettings: (SettingsPane) -> Void
    private let onDelete: (SessionItem) -> Void
    private let onAsk: () -> Void
    private let onNewAsk: () -> Void
    private let ask: Ask
    @State private var renaming = false
    @State private var newTitle = ""
    @State private var widthClass = WidthClass.regular
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The text the save panel is writing, while it is open.
    @State private var exporting: TextFile?

    /// `onAsk` starts the meeting's chat as Ask opens, `onNewAsk` afresh (the panel's New Chat); `ask` is its view.
    public init(
        model: MeetingViewModel, openSettings: @escaping (SettingsPane) -> Void,
        onDelete: @escaping (SessionItem) -> Void, onAsk: @escaping () -> Void, onNewAsk: @escaping () -> Void,
        @ViewBuilder ask: () -> Ask
    ) {
        self.model = model
        self.openSettings = openSettings
        self.onDelete = onDelete
        self.onAsk = onAsk
        self.onNewAsk = onNewAsk
        self.ask = ask()
    }

    public var body: some View {
        VStack(spacing: .zero) {
            // The body crossfades once per stage (docs/UI.md §6-7), never on each change inside it.
            tab.frame(maxWidth: .infinity, maxHeight: .infinity)
                .motion(Motion.standard, value: bodyStage)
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
            // Stop: the recorder crossfades to the player, in the bar alone.
            bottomBar.motion(Motion.standard, value: model.recording == nil)
        }
        .measuresWidthClass($widthClass)
        .fileExporter(
            isPresented: Binding(get: { exporting != nil }, set: { if !$0 { exporting = nil } }), document: exporting,
            contentType: exporting?.contentType ?? .plainText, defaultFilename: model.detail?.title
        ) { result in
            exporting = nil
            if case .failure = result { model.failure = MeetingCopy.actionFailed }
        }
        // While finding, the subtitle counts the matches ("3 of 12"); Return or ⌘G steps to the next, ⇧⌘G back.
        .navigationSubtitle(
            model.findQuery.isEmpty || !model.canFind
                ? model.detail.map(MeetingCopy.subtitle) ?? ""
                : MeetingCopy.matches(model.currentMatch, of: model.matchTargets.count)
        )
        .searchable(text: $model.findQuery, placement: .toolbar, prompt: MeetingCopy.find)
        .onSubmit(of: .search) { model.stepMatch() }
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
            ForEach(model.tabs, id: \.self) { tab in Text(title(tab)).tag(tab) }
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
            // The Mac's Find Next and Find Previous keys step through ⌘F's matches.
            Button(MeetingCopy.findNext) { model.stepMatch() }
                .keyboardShortcut("g")
                .disabled(model.matchTargets.isEmpty)
            Button(MeetingCopy.findPrevious) { model.stepMatch(-1) }
                .keyboardShortcut("g", modifiers: [.command, .shift])
                .disabled(model.matchTargets.isEmpty)
            Divider()
            Button(MeetingCopy.copySummary) { copy(.summary) }.disabled(model.detail?.summary == nil)
            Button(MeetingCopy.copyTranscript) { copy(.transcript) }.disabled(model.turnCount == 0)
            Menu(MeetingCopy.export) {
                ForEach(MeetingExport.Format.allCases, id: \.self) { format in
                    Button(MeetingCopy.exportAs(format)) {
                        Task {
                            if let text = await model.exportText(format, .all) {
                                exporting = TextFile(text, contentType: format.contentType)
                            }
                        }
                    }
                }
            }
            if let recording = model.recordingURL {
                Button(MeetingCopy.showRecording) { NSWorkspace.shared.activateFileViewerSelecting([recording]) }
            }
            Divider()
            Button(MeetingCopy.delete, role: .destructive) {
                if let detail = model.detail { onDelete(.meeting(detail.row)) }
            }
        } label: {
            Label(MeetingCopy.more, systemImage: "ellipsis")
        }
        .help(MeetingCopy.more)
    }

    /// Copies `part` of the meeting as Markdown, which pastes as formatted text in most apps.
    private func copy(_ part: MeetingExport.Part) {
        Task { if let text = await model.exportText(.markdown, part) { Clipboard.copy(text) } }
    }

    /// The last failed action and Rust's phase as one notice with its one action: the first thing on every tab.
    @ViewBuilder private var notices: some View {
        let notice = model.detail.flatMap { detail in
            MeetingCopy.notice(detail.phase, progress: model.progress).map { (detail.phase, $0.0, $0.1) }
        }
        // To-do failures show on the To-dos tab's own list; elsewhere here.
        let todoFailure = model.tab == .todos ? nil : model.todos.failure
        let liveStopped = model.recording != nil && !model.live.reason.isEmpty
        if model.failure != nil || model.notesFailure != nil || todoFailure != nil || notice != nil || liveStopped {
            VStack(alignment: .leading, spacing: Spacing.small) {
                if let failure = model.failure { FailureNote(failure) }
                if let notesFailure = model.notesFailure { FailureNote(notesFailure) }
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
        }
    }

    /// A tab's title: the first is the live Transcript while it records, the Meeting after.
    private func title(_ tab: MeetingViewModel.Tab) -> String {
        switch tab {
        case .meeting: model.recording == nil ? MeetingCopy.meeting : MeetingCopy.transcript
        case .notes: MeetingCopy.notes
        case .todos: MeetingCopy.todos(model.todos.openCount)
        }
    }

    @ViewBuilder private var tab: some View {
        switch model.tab {
        case .meeting where model.recording != nil:
            // While it records: the live turns, and each side's words still being revised, faint.
            if model.live.turns.isEmpty && model.live.partial.isEmpty {
                emptyOrLoading(MeetingCopy.listening, systemImage: "waveform", message: MeetingCopy.listeningMessage)
            } else {
                page {
                    // Its own stack, so the turns sit a turn's gap apart, not the page's section gap.
                    VStack(alignment: .leading, spacing: .zero) {
                        TranscriptTab(
                            turns: model.live.turns, drafts: model.live.partial, playing: nil, canPlay: false,
                            onPlay: { _ in })
                    }
                }
            }
        case .meeting:
            if let detail = model.detail, detail.summary != nil || detail.turnCount > 0 {
                meetingPage(detail)
            } else if model.detail?.phase == .transcribing {
                // Rust is writing the transcript: turn-shaped placeholders under the notice's progress until it lands.
                page { PlaceholderRows(.turn) }
            } else {
                emptyOrLoading(
                    MeetingCopy.noTranscriptTitle, systemImage: "text.bubble", message: MeetingCopy.noTranscript)
            }
        case .notes:
            if let detail = model.detail {
                page {
                    NotesEditor(
                        document: detail.id, text: model.notes, placeholder: MeetingCopy.notesPlaceholder,
                        onEdit: model.editNotes)
                }
            } else {
                loading
            }
        case .todos:
            // The To-dos screen's own list, filtered to this meeting: the same columns, groups and width.
            VStack(spacing: .zero) {
                notices.padding([.horizontal, .top], widthClass.gutter)
                ColumnList(
                    columns: TodoList.columns(showsOwner: true), phase: model.todos.phase,
                    empty: TodoList.empty(meeting: true), noMatch: TodoList.noMatch, failure: model.todos.failure,
                    paging: model.todos.paging
                ) {
                    TodoList(model: model.todos)
                }
                .modifier(TodoKeys(model: model.todos))
            }
        }
    }

    /// The meeting in one scroll (summary, chapters, transcript); the turns are the page's own lazy rows, for ⌘F.
    private func meetingPage(_ detail: MeetingDetail) -> some View {
        let canPlay = model.playback.duration > 0
        return ScrollViewReader { proxy in
            DestinationPage(paging: model.turnPaging) {
                VStack(alignment: .leading, spacing: Layout.sectionGap) {
                    notices
                    summarySections(detail, canPlay: canPlay)
                    if !model.turns.isEmpty { SectionHeading(MeetingCopy.transcript, systemImage: "text.bubble") }
                }
                .padding(.bottom, Spacing.small)
                TranscriptTab(
                    turns: model.turns, playing: model.playingTurn, canPlay: canPlay,
                    onPlay: model.play(fromMs:), matches: model.matches.turns)
                if model.turnsFailed {
                    FailureNote(
                        MeetingCopy.turnsFailed, action: (SharedCopy.tryAgain, { Task { await model.retryTurns() } }))
                } else if model.turnPaging.hasMore {
                    // The next turns' placeholders, under the transcript, only if their page is slow.
                    LoadingGate(isLoading: model.isLoadingTurns) { show in
                        if show == .placeholder { PlaceholderRows(.turn, count: Layout.placeholderMoreTurns) }
                    }
                }
            }
            // A match: its pages read first (`revealCurrentMatch`), then the scroll, once the rows exist.
            .task(id: model.currentTarget) { await model.revealCurrentMatch() }
            .onChange(of: model.revealed) { _, reveal in
                guard let reveal else { return }
                withAnimation(Motion.animation(Motion.messageSend, reduceMotion: reduceMotion)) {
                    proxy.scrollTo(reveal.target, anchor: .center)
                }
            }
        }
    }

    /// The summary (or its placeholders while Rust writes it) and the chapters.
    @ViewBuilder private func summarySections(_ detail: MeetingDetail, canPlay: Bool) -> some View {
        if detail.summary == nil && detail.phase == .summarizing {
            VStack(alignment: .leading, spacing: Spacing.small) {
                SectionHeading(MeetingCopy.summary, systemImage: "doc.text")
                PlaceholderRows(.turn, count: Layout.placeholderSectionRows)
            }
        }
        if let summary = detail.summary {
            VStack(alignment: .leading, spacing: Spacing.small) {
                SectionHeading(MeetingCopy.summary, systemImage: "doc.text")
                SummaryTab(summary: summary, todos: model.todos) { model.tab = .todos }
            }
            if !summary.chapters.isEmpty {
                ChaptersSection(
                    chapters: summary.chapters, matches: model.matches.chapters, canPlay: canPlay,
                    onPlay: model.play(fromMs:))
            }
        }
    }

    /// The meeting still loading: the page frame, with placeholders only if it takes a while (docs/UI.md §6).
    private var loading: some View {
        DestinationPage(isLoading: true, placeholder: .turns) { EmptyView() }
    }

    /// What the body shows, the one value its crossfade follows (docs/UI.md §6-7).
    private enum BodyStage: Equatable {
        case opening, live, transcribing, summarizing, content, empty
    }

    private var bodyStage: BodyStage {
        guard let detail = model.detail else { return .opening }
        if model.recording != nil || detail.phase == .recording { return .live }
        if detail.summary == nil && detail.phase == .summarizing { return .summarizing }
        if detail.summary != nil || detail.turnCount > 0 { return .content }
        return detail.phase == .transcribing ? .transcribing : .empty
    }

    /// A tab in the page's one frame: its notices, then its content, a section gap apart; `paging` pages its end.
    private func page(@ViewBuilder content: () -> some View) -> some View {
        DestinationPage {
            VStack(alignment: .leading, spacing: Layout.sectionGap) {
                notices
                content()
            }
        }
    }

    /// A tab with nothing yet: its notices on top, then the system's empty view centred; placeholders until it loads.
    @ViewBuilder private func emptyOrLoading(_ title: String, systemImage: String, message: String) -> some View {
        if model.detail == nil {
            loading
        } else {
            VStack(spacing: .zero) {
                notices.pageColumn().padding(.top, widthClass.gutter)
                EmptyState(title, systemImage: systemImage, message: message)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }

    /// The ＋ menu: Ask (the meeting's chat) and New To-do (filed under the meeting); Edit reuses the to-do panel.
    private var panels: [FloatingItem<MeetingViewModel.Panel>] {
        [
            FloatingItem(
                .ask, title: MeetingCopy.ask, glyph: .mark, barTitle: MeetingCopy.askTitle(model.title),
                barAction: PanelBarAction("plus", help: SharedCopy.newChat, action: onNewAsk)),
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
            onDelete: { _ in }, onAsk: {}, onNewAsk: {}
        ) { EmptyView() }
    }
}
