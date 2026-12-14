import AppKit
import Client
import SwiftUI
import UI

/// A meeting's page (design-system §7): every tab in Summary's frame, notices first, its dock at the bottom.
public struct MeetingView: View {
    @Bindable var model: MeetingViewModel
    private let openSettings: (SettingsPane) -> Void
    private let onRename: (SessionItem) -> Void
    private let onDelete: (SessionItem) -> Void
    private let onAsk: () -> Void
    @State private var widthClass = WidthClass.regular
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The text the save panel is writing, while it is open.
    @State private var exporting: TextFile?
    /// The find bar is open (⌘F).
    @State private var isFinding = false
    /// Where the live transcript is scrolled: at its newest line unless the reader scrolled up.
    @State private var livePosition = ScrollPosition(edge: .bottom)

    /// `onRename` and `onDelete` are the shell's (they ask first); `onAsk` starts the meeting's chat as Ask opens.
    public init(
        model: MeetingViewModel, openSettings: @escaping (SettingsPane) -> Void,
        onRename: @escaping (SessionItem) -> Void, onDelete: @escaping (SessionItem) -> Void,
        onAsk: @escaping () -> Void
    ) {
        self.model = model
        self.openSettings = openSettings
        self.onRename = onRename
        self.onDelete = onDelete
        self.onAsk = onAsk
    }

    public var body: some View {
        // The body crossfades once per stage (docs/UI.md §6-7); the notices own their crossfade.
        tab.frame(maxWidth: .infinity, maxHeight: .infinity)
            .motion(Motion.standard, value: model.bodyStage)
            // ⌘F's bar under the toolbar, over the page column only; Return or ⌘G steps to the next match, ⇧⌘G back.
            .safeAreaInset(edge: .top, spacing: .zero) {
                if isFinding && model.canFind {
                    FindBar(
                        MeetingCopy.find, query: $model.findQuery,
                        position: model.findQuery.isEmpty
                            ? nil : MeetingCopy.matches(model.currentMatch, of: model.matchTargets.count),
                        onStep: model.stepMatch, onClose: closeFind
                    )
                    .transition(.opacity)
                }
            }
            .motion(Motion.quick, value: isFinding)
            .pageDock(
                audio: audio, actions: dockActions,
                isAsking: Binding(get: { model.panel == .ask }, set: { model.panel = $0 ? .ask : nil }),
                isPaneOpen: Binding(get: { model.panel != nil }, set: { model.panel = $0 ? .ask : nil }),
                isReady: model.detail != nil
            )
            .onChange(of: model.panel) { _, panel in if panel == .ask { onAsk() } }
            .modifier(TodoDeleteConfirmation(model: model.todos))
            .measuresWidthClass($widthClass)
            .fileExporter(
                isPresented: Binding(get: { exporting != nil }, set: { if !$0 { exporting = nil } }),
                document: exporting,
                contentType: exporting?.contentType ?? .plainText, defaultFilename: model.detail?.title
            ) { result in
                exporting = nil
                if case .failure = result { model.failure = MeetingCopy.actionFailed }
            }
            .navigationSubtitle(model.detail.map(MeetingCopy.subtitle) ?? "")
            .toolbar {
                ToolbarItem(placement: .principal) { tabPicker }
                // The page's own actions in one group, one glass capsule.
                ToolbarItemGroup {
                    moreMenu
                    if model.canFind {
                        Button(MeetingCopy.find, systemImage: "magnifyingglass") {
                            if isFinding { closeFind() } else { isFinding = true }
                        }
                        .keyboardShortcut("f")
                        .help(MeetingCopy.find)
                    }
                }
            }
            .task { await model.load() }
            .onDisappear { model.playback.pause() }
    }

    /// The dock's actions beside Ask: on the To-dos tab, New To-do (its form in the side pane).
    private var dockActions: [PageAction] {
        guard model.tab == .todos else { return [] }
        return [PageAction(MeetingCopy.newTodo, systemImage: "plus") { model.panel = .newTodo }]
    }

    /// Puts the find bar away, its words with it.
    private func closeFind() {
        isFinding = false
        model.findQuery = ""
    }

    /// The dock's audio: the recording pill or the player; none for a meeting with neither.
    private var audio: MeetingDock? {
        model.dock.map { dock in
            MeetingDock(
                dock, model: model.speechModel.map(ModelBadge.init), onPause: { Task { await model.pauseRecording() } },
                onResume: { Task { await model.resumeRecording() } },
                onStop: { Task { await model.stopRecording(saveForLater: false) } },
                onSaveForLater: { Task { await model.stopRecording(saveForLater: true) } })
        }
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
            Button(SharedCopy.renameEllipsis) {
                if let detail = model.detail { onRename(.meeting(detail.row)) }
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
            Button(SharedCopy.deleteEllipsis, role: .destructive) {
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

    /// The last failed action, the recording's notices and Rust's phase with its one action: first on every tab.
    @ViewBuilder private var notices: some View {
        // A stop by the recording check says so in the phase notice's place.
        let stoppedBySilence = model.notices.contains { if case .stoppedBySilence = $0 { true } else { false } }
        let notice =
            stoppedBySilence
            ? nil
            : model.detail.flatMap { detail in
                MeetingCopy.notice(detail.phase, progress: model.progress).map { (detail.phase, $0.0, $0.1) }
            }
        // To-do failures show on the To-dos tab's own list; elsewhere here.
        let todoFailure = model.tab == .todos ? nil : model.todos.failure
        // A group, so the notices' own crossfade covers the block appearing too, and no block adds no gap.
        Group {
            if model.failure != nil || model.notes.failure != nil || todoFailure != nil || notice != nil
                || !model.notices.isEmpty
            {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    if let failure = model.failure { FailureNote(failure) }
                    if let failure = model.notes.failure { FailureNote(failure) }
                    if let todoFailure { FailureNote(todoFailure) }
                    ForEach(model.notices) { recordingNotice($0) }
                    if let (phase, title, message) = notice {
                        Notice(
                            title, message: message, systemImage: phase.systemImage, tone: phase.noticeTone,
                            isWorking: phase == .transcribing || phase == .summarizing, action: noticeAction(phase)
                        )
                    }
                }
            }
        }
        .motion(Motion.standard, value: model.notices)
    }

    /// One of the recording's notices (spec recording-ux §2): quiet, in the page, never on the dock.
    private func recordingNotice(_ notice: MeetingNotice) -> UI.Notice {
        switch notice {
        case .liveStopped:
            // The reassurance, never a raw model error (Rust logs the reason).
            Notice(
                MeetingCopy.liveStopped, message: MeetingCopy.liveStoppedMessage, systemImage: "waveform.slash",
                tone: .warning)
        case .sourceDropped(let source, let othersRecording):
            Notice(
                MeetingCopy.sourceStopped(source),
                message: MeetingCopy.sourceStoppedMessage(source, othersRecording: othersRecording),
                systemImage: "exclamationmark.triangle", tone: .warning)
        case .stillRecording(let minutes):
            Notice(
                MeetingCopy.stillRecording, message: MeetingCopy.nothingHeard(minutes),
                systemImage: SessionSymbol.meeting, action: PageAction(MeetingCopy.keep) { model.keepRecording() },
                secondaryAction: PageAction(MeetingCopy.stopRecording) {
                    Task { await model.stopRecording(saveForLater: false) }
                })
        case .stoppedBySilence(let minutes, let phase):
            Notice(
                MeetingCopy.stoppedBySilence(minutes), message: MeetingCopy.stoppedBySilenceMessage(phase),
                systemImage: phase.systemImage, tone: phase.noticeTone, action: noticeAction(phase))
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
            switch model.bodyStage {
            case .listening:
                emptyOrLoading(
                    MeetingCopy.listening, systemImage: SessionSymbol.meeting, message: MeetingCopy.listeningMessage,
                    activity: .variableColor)
            case .notLive(let manual):
                emptyOrLoading(
                    MeetingCopy.recording, systemImage: MeetingPhase.recording.systemImage,
                    message: MeetingCopy.notLiveMessage(manual: manual), tint: MeetingPhase.recording.tint)
            default:
                // The live turns, then each side's words still settling; it follows the newest unless scrolled up.
                page {
                    // Its own stack, so the turns sit a turn's gap apart, not the page's section gap.
                    VStack(alignment: .leading, spacing: .zero) {
                        TranscriptTab(
                            turns: model.live.turns, drafts: model.live.partial, settlesNewest: true, playing: nil,
                            canPlay: false,
                            onPlay: { _ in })
                    }
                }
                .followsEnd($livePosition, newest: AnyHashable(model.live))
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
                        document: detail.id, text: model.notes.text, placeholder: MeetingCopy.notesPlaceholder,
                        onEdit: model.notes.edit)
                }
                .engineOutline(document: detail.id)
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
            DestinationPage(paging: model.turnPaging, outline: detail.summary.map(SummaryTab.outline) ?? Outline()) {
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
    @ViewBuilder private func emptyOrLoading(
        _ title: String, systemImage: String, message: String, tint: Color = Palette.secondaryText,
        activity: SymbolActivity = .none
    ) -> some View {
        if model.detail == nil {
            loading
        } else {
            VStack(spacing: .zero) {
                notices.pageColumn().padding(.top, widthClass.gutter)
                EmptyState(title, systemImage: systemImage, message: message, tint: tint)
                    .symbolActivity(activity)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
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

}

#Preview("Meeting", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Weekly standup") {
        MeetingView(
            model: MeetingViewModel(client: MockClient.demo(), id: "meeting-standup"), openSettings: { _ in },
            onRename: { _ in }, onDelete: { _ in }, onAsk: {})
    }
}
