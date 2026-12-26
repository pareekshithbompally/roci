#if os(macOS)
    import AppKit
    import Client
    import SwiftUI
    import UI

    /// A meeting's page (design-system §7): its banner and notices over the tab, all in the page column; its dock at the bottom.
    public struct MeetingView: View {
        @Bindable var model: MeetingViewModel
        /// The calendar can be read, so a meeting can be linked to an event.
        private let canLinkEvent: Bool
        private let openSettings: (SettingsPane) -> Void
        private let onRename: (SessionItem) -> Void
        private let onDelete: (SessionItem) -> Void
        private let onAsk: () -> Void
        @Environment(\.accessibilityReduceMotion) private var reduceMotion
        /// The text the save panel is writing, while it is open.
        @State private var exporting: TextFile?
        @State private var isLinkingEvent = false

        /// `onRename` and `onDelete` are the shell's (they ask first); `onAsk` starts the meeting's chat as Ask opens.
        public init(
            model: MeetingViewModel, canLinkEvent: Bool, openSettings: @escaping (SettingsPane) -> Void,
            onRename: @escaping (SessionItem) -> Void, onDelete: @escaping (SessionItem) -> Void,
            onAsk: @escaping () -> Void
        ) {
            self.model = model
            self.canLinkEvent = canLinkEvent
            self.openSettings = openSettings
            self.onRename = onRename
            self.onDelete = onDelete
            self.onAsk = onAsk
        }

        public var body: some View {
            // The body crossfades once per stage (docs/UI.md §6-7); the notices own their crossfade.
            tab.frame(maxWidth: .infinity, maxHeight: .infinity)
                .motion(Motion.standard, value: model.bodyStage)
                .pageNotices(isShown: hasNotices) { notices }
                .pageSurface(surface, query: $model.findQuery, perform: perform)
                .askPane(about: model.detail?.id, start: onAsk)
                // New To-do and a row's Edit open the form in the pane; saved or closed, the pane closes with it.
                .formPane(isOpen: Bindable(model.todos).isFormOpen)
                .modifier(TodoDeleteConfirmation(model: model.todos))
                .sheet(
                    item: Binding(
                        get: { model.isRedoOpen ? model.redo : nil },
                        set: { if $0 == nil, model.isRedoOpen { model.cancelRedo() } })
                ) { redo in
                    RedoSheet(model: redo, onCancel: model.cancelRedo) { Task { await model.runRedo() } }
                }
                .sheet(item: Bindable(model).correcting) { correcting in
                    CorrectNameSheet(
                        model: correcting, onCancel: { model.correcting = nil }, onCorrected: finishCorrecting)
                }
                .sheet(isPresented: $isLinkingEvent) {
                    if let day = model.detail?.createdAt {
                        EventPicker(day: day, client: model.client) { event in
                            isLinkingEvent = false
                            if let event { Task { await model.attach(event) } }
                        }
                    }
                }
                .measuresWidthClass()
                .fileExporter(
                    isPresented: Binding(get: { exporting != nil }, set: { if !$0 { exporting = nil } }),
                    document: exporting,
                    contentType: exporting?.contentType ?? .plainText, defaultFilename: model.detail?.title
                ) { result in
                    exporting = nil
                    if case .failure = result { model.failure = MeetingCopy.actionFailed }
                }
                .task { await model.load() }
                .onDisappear { model.playback.pause() }
        }

        /// The page's chrome: its tabs, ⋯, Find, the dock and what the side pane holds.
        private var surface: PageSurface {
            PageSurface(
                banner: PageBanner(
                    title: model.title, line: model.detail.map(MeetingCopy.subtitle),
                    badge: .symbol(SessionSymbol.meeting), faces: model.detail?.guests ?? []),
                tabs: SurfaceTabs(
                    model.tabs.map { .init($0.surfaceID, title: title($0)) }, selected: model.tab.surfaceID),
                more: more,
                create: model.tab == .todos
                    ? SurfaceAction(Action.newTodo.rawValue, title: MeetingCopy.newTodo, systemImage: "plus") : nil,
                search: model.canFind
                    ? .find(
                        prompt: MeetingCopy.find,
                        position: model.findQuery.isEmpty
                            ? nil : MeetingCopy.matches(model.currentMatch, of: model.matchTargets.count))
                    : nil,
                dock: SurfaceDock(
                    audio: model.dock.map { SurfaceDock.Audio($0, model: model.speechModel.map(ModelBadge.init)) },
                    hasAsk: true, isReady: model.detail != nil),
                pane: [.ask, .form])
        }

        /// ⋯: the meeting's commands, in the groups the menu shows them.
        private var more: SurfaceAction {
            let noMatches = model.matchTargets.isEmpty
            var files = [
                SurfaceAction(
                    Action.copySummary.rawValue, title: MeetingCopy.copySummary, isEnabled: model.detail?.summary != nil
                ),
                SurfaceAction(
                    Action.copyTranscript.rawValue, title: MeetingCopy.copyTranscript, isEnabled: model.turnCount > 0),
                SurfaceAction(
                    Action.export.rawValue, title: MeetingCopy.export,
                    kind: .menu([
                        SurfaceSection(
                            items: MeetingExport.Format.allCases.map {
                                SurfaceAction(Self.exportID($0), title: MeetingCopy.exportAs($0))
                            })
                    ])),
            ]
            if model.recordingURL != nil {
                files.append(SurfaceAction(Action.showRecording.rawValue, title: MeetingCopy.showRecording))
            }
            return SurfaceAction(
                Action.more.rawValue, title: MeetingCopy.more, systemImage: "ellipsis",
                kind: .menu([
                    SurfaceSection(
                        items: [
                            SurfaceAction(Action.rename.rawValue, title: SharedCopy.renameEllipsis),
                            SurfaceAction(
                                Action.correctName.rawValue, title: MeetingCopy.correctNameEllipsis,
                                isEnabled: model.detail?.isTextSettled == true),
                        ] + (canLinkEvent ? [calendarEvent] : [])),
                    SurfaceSection(items: [
                        SurfaceAction(
                            Action.redo.rawValue, title: MeetingCopy.redoEllipsis, isEnabled: model.canRedo),
                        SurfaceAction(
                            Action.restore.rawValue, title: MeetingCopy.restoreVersion,
                            isEnabled: model.detail?.canRestore == true),
                    ]),
                    // The Mac's Find Next and Find Previous keys step through ⌘F's matches.
                    SurfaceSection(items: [
                        SurfaceAction(
                            Action.findNext.rawValue, title: MeetingCopy.findNext, isEnabled: !noMatches,
                            shortcut: KeyboardShortcut("g")),
                        SurfaceAction(
                            Action.findPrevious.rawValue, title: MeetingCopy.findPrevious, isEnabled: !noMatches,
                            shortcut: KeyboardShortcut("g", modifiers: [.command, .shift])),
                    ]),
                    SurfaceSection(items: files),
                    SurfaceSection(items: [
                        SurfaceAction(Action.delete.rawValue, title: SharedCopy.deleteEllipsis, role: .destructive)
                    ]),
                ]))
        }

        /// Links it to its calendar event, or lets that go.
        private var calendarEvent: SurfaceAction {
            model.detail?.calendarEventId == nil
                ? SurfaceAction(
                    Action.linkEvent.rawValue, title: MeetingCopy.linkEventEllipsis, isEnabled: model.detail != nil)
                : SurfaceAction(Action.unlinkEvent.rawValue, title: MeetingCopy.unlinkEvent)
        }

        /// The page's actions, by their ids in the surface.
        private enum Action: String {
            case more, rename, correctName, redo, restore, findNext, findPrevious, copySummary, copyTranscript, export,
                showRecording, linkEvent, unlinkEvent
            case delete, newTodo
        }

        private static func exportID(_ format: MeetingExport.Format) -> String { "\(Action.export.rawValue).\(format)" }

        /// What the person did on the page's chrome.
        private func perform(_ event: SurfaceEvent) {
            switch event {
            case .tab(let id):
                if let tab = MeetingViewModel.Tab(surfaceID: id) { model.tab = tab }
            case .find(let step):
                model.stepMatch(step)
            case .audio(.pause): Task { await model.pauseRecording() }
            case .audio(.resume): Task { await model.resumeRecording() }
            case .audio(.stop): Task { await model.stopRecording(saveForLater: false) }
            case .audio(.saveForLater): Task { await model.stopRecording(saveForLater: true) }
            case .action(let id):
                if let format = MeetingExport.Format.allCases.first(where: { Self.exportID($0) == id }) {
                    export(format)
                } else if let action = Action(rawValue: id) {
                    perform(action)
                }
            // A page has no switcher: that is a pane's title.
            case .switcher: break
            }
        }

        private func perform(_ action: Action) {
            switch action {
            case .rename: if let detail = model.detail { onRename(.meeting(detail.row)) }
            case .correctName: model.openCorrectName()
            case .linkEvent: isLinkingEvent = true
            case .unlinkEvent: Task { await model.attach(nil) }
            case .redo: Task { await model.openRedo() }
            case .restore: Task { await model.restoreVersion() }
            case .findNext: model.stepMatch()
            case .findPrevious: model.stepMatch(-1)
            case .copySummary: copy(.summary)
            case .copyTranscript: copy(.transcript)
            case .showRecording:
                if let recording = model.recordingURL { NSWorkspace.shared.activateFileViewerSelecting([recording]) }
            case .delete: if let detail = model.detail { onDelete(.meeting(detail.row)) }
            case .newTodo: model.todos.isFormOpen = true
            case .more, .export: break
            }
        }

        private func finishCorrecting() {
            Task { await model.finishCorrecting() }
        }

        /// Writes the meeting in `format` to the save panel.
        private func export(_ format: MeetingExport.Format) {
            Task {
                if let text = await model.exportText(format, .all) {
                    exporting = TextFile(text, contentType: format.contentType)
                }
            }
        }

        /// Copies `part` of the meeting as Markdown, which pastes as formatted text in most apps.
        private func copy(_ part: MeetingExport.Part) {
            Task { if let text = await model.exportText(.markdown, part) { Clipboard.copy(text) } }
        }

        /// The last failed action, the recording's notices and Rust's phase with its one action: placed once, over every tab.
        private var notices: some View {
            VStack(alignment: .leading, spacing: Spacing.small) {
                ForEach(failures, id: \.self) { FailureNote($0) }
                ForEach(model.notices) { recordingNotice($0) }
                if let (phase, title, message) = phaseNotice {
                    Notice(
                        title, message: message, systemImage: phase.systemImage, tone: phase.noticeTone,
                        isWorking: phase == .transcribing || phase == .summarizing, action: noticeAction(phase)
                    )
                }
            }
            .motion(Motion.standard, value: model.notices)
        }

        private var failures: [String] {
            [model.failure, model.notes.failure, model.todos.failure].compactMap(\.self)
        }

        private var hasNotices: Bool { !failures.isEmpty || !model.notices.isEmpty || phaseNotice != nil }

        /// Rust's phase in words; a stop by the recording check says so in its place.
        private var phaseNotice: (phase: MeetingPhase, title: String, message: String?)? {
            let stoppedBySilence = model.notices.contains { if case .stoppedBySilence = $0 { true } else { false } }
            guard !stoppedBySilence, let detail = model.detail else { return nil }
            return MeetingCopy.notice(detail.phase, progress: model.progress, hasTranscript: detail.turnCount > 0)
                .map { (detail.phase, $0.0, $0.1) }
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
            case .related: PeopleCopy.related
            }
        }

        @ViewBuilder private var tab: some View {
            switch model.tab {
            case .meeting where model.recording != nil:
                switch model.bodyStage {
                case .listening:
                    emptyOrLoading(
                        MeetingCopy.listening, systemImage: SessionSymbol.meeting,
                        message: MeetingCopy.listeningMessage,
                        activity: .variableColor)
                case .notLive(let manual):
                    emptyOrLoading(
                        MeetingCopy.recording, systemImage: MeetingPhase.recording.systemImage,
                        message: MeetingCopy.notLiveMessage(manual: manual), tint: MeetingPhase.recording.tint)
                default:
                    // The live turns, the newest still settling; it follows the newest unless scrolled up.
                    DestinationPage(newest: AnyHashable(model.live)) {
                        // Its own stack, so the turns sit a turn's gap apart, not the page's section gap.
                        VStack(alignment: .leading, spacing: .zero) {
                            TranscriptTab(
                                turns: model.live.turns, settlesNewest: true, playing: nil,
                                canPlay: false,
                                onPlay: { _ in })
                        }
                    }
                }
            case .meeting:
                if let detail = model.detail, detail.summary != nil || detail.turnCount > 0 {
                    meetingPage(detail)
                } else if model.detail?.phase == .transcribing {
                    // Rust is writing the transcript: the lines stand for it under the notice's progress until it lands.
                    page { PageSection(MeetingCopy.transcript) { PlaceholderRows(.paragraph) } }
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
                // The To-dos screen's own list, filtered to this meeting, in the page column as every tab is.
                ListPage(
                    width: .reading, phase: model.todos.phase, empty: TodoList.empty(meeting: true),
                    noMatch: TodoList.noMatch, paging: model.todos.paging
                ) {
                    TodoList(model: model.todos)
                }
                .modifier(TodoKeys(model: model.todos))
            case .related: RelatedTab(model: model)
            }
        }

        /// The meeting in one scroll (summary, chapters, transcript); the turns are the page's own lazy rows, for ⌘F.
        private func meetingPage(_ detail: MeetingDetail) -> some View {
            let canPlay = model.playback.duration > 0
            return ScrollViewReader { proxy in
                DestinationPage(
                    paging: model.turnPaging,
                    outline: MeetingSection.outline(
                        detail.summary, turns: model.turns, hasMore: model.turnPaging.hasMore),
                    reach: { await model.readChapter($0).map(MeetingSection.turn) }, place: model.place
                ) {
                    VStack(alignment: .leading, spacing: Layout.sectionGap) {
                        summarySections(detail, canPlay: canPlay)
                        if !model.turns.isEmpty {
                            SectionHeading(MeetingSection.transcript.title, anchor: MeetingSection.transcript.id)
                        }
                    }
                    .padding(.bottom, Spacing.small)
                    .motion(Motion.standard, value: detail.summary == nil)
                } content: {
                    TranscriptTab(
                        turns: model.turns, chapters: detail.summary?.chapters ?? [], playing: model.playingTurn,
                        playingLine: model.playingLine, canPlay: canPlay, onPlay: model.play(fromMs:),
                        matches: model.matches.turns)
                    if model.turnsFailed {
                        FailureNote(
                            MeetingCopy.turnsFailed,
                            action: (SharedCopy.tryAgain, { Task { await model.retryTurns() } }))
                    } else if model.turnPaging.hasMore {
                        // The next turns' placeholders, under the transcript, only if their page is slow.
                        LoadingGate(isLoading: model.isLoadingTurns) { show in
                            if show == .placeholder { PlaceholderRows(.turn, count: Layout.placeholderTurns) }
                        }
                    }
                }
                // A name right-clicked in the text opens Correct Name's form there.
                .textAction(MeetingCopy.correctNameEllipsis, isEnabled: detail.isTextSettled) { words, close in
                    CorrectNameHere(model: model.makeCorrection(of: words), onCancel: close) {
                        close()
                        finishCorrecting()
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
                PageSection(MeetingCopy.summary) {
                    PlaceholderRows(.paragraph)
                }
            }
            if let summary = detail.summary {
                PageSection(MeetingSection.summary.title, anchor: MeetingSection.summary.id) {
                    SummaryTab(summary: summary)
                }
                if !summary.chapters.isEmpty {
                    ChaptersSection(
                        chapters: summary.chapters, matches: model.matches.chapters, canPlay: canPlay,
                        onOpen: { index in Task { await model.openChapter(index) } },
                        section: { await model.exportText(.markdown, .chapter($0)) })
                }
            }
        }

        /// The meeting still loading: the page frame, with placeholders only if it takes a while (docs/UI.md §6).
        private var loading: some View {
            DestinationPage(isLoading: true, placeholder: .turns) { EmptyView() }
        }

        /// A tab in the page's one frame.
        private func page(@ViewBuilder content: () -> some View) -> some View {
            DestinationPage { content() }
        }

        /// A tab with nothing yet: the system's empty view centred; placeholders until it loads.
        @ViewBuilder private func emptyOrLoading(
            _ title: String, systemImage: String, message: String, tint: Color = Palette.secondaryText,
            activity: SymbolActivity = .none
        ) -> some View {
            if model.detail == nil {
                loading
            } else {
                StillPage {
                    EmptyState(title, systemImage: systemImage, message: message, tint: tint).symbolActivity(activity)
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
                model: MeetingViewModel(client: MockClient.demo(), id: "meeting-standup"), canLinkEvent: true,
                openSettings: { _ in },
                onRename: { _ in }, onDelete: { _ in }, onAsk: {})
        }
    }
#endif
