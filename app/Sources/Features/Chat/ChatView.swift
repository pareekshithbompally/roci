import Client
import SwiftUI
import UI

/// A chat: its conversation, its composer, and the cards that ask the person something.
public struct ChatView: View {
    @Bindable private var model: ChatViewModel
    private let appName: String
    private let showToolActivity: Bool
    private let recorder: RecorderState
    private let onRecord: () -> Void
    private let openSettings: (SettingsPane) -> Void
    /// Dictation in the composer; nil hides the mic.
    private let voice: VoiceViewModel?
    /// The suggestions under a new chat's composer; nil has none.
    private let startCards: StartCardsModel?
    /// Each change focuses the composer (⌘L).
    private let focusRequest: Int
    @State private var composerFocused = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Where the conversation is scrolled: by the reader, the jump-to-end button, and once per question sent.
    @State private var position: ScrollPosition
    /// Where the conversation opens.
    @State private var spot: PagePlace.Spot
    /// The conversation's visible height and the sent question's height: the newest turn's room is made from them.
    @State private var viewportHeight: CGFloat
    @State private var sentQuestionHeight: CGFloat
    /// The sent question that has risen: each does once.
    @State private var raisedQuestion: String?
    /// The iPhone's keyboard is up or on its way down: the view changes height with it, which would stop a rise.
    @State private var isKeyboardUp = false
    /// How far the sent question was from the top as it waits for the keyboard; nil while its row isn't built.
    @State private var waitingDistance: CGFloat?
    /// The chat's whole height: with the composer's, how far the first question rises.
    @State private var pageHeight: CGFloat = 0
    /// The composer's height, so the first question can rise from its edge as later ones are pushed from it.
    @State private var composerHeight: CGFloat = 0
    /// It has a page of its own, with the page's chrome; else it is an Ask panel. One or the other for its whole life.
    private let isPage: Bool
    /// A saved chat's own Rename and Delete, on its page's ⋯; none until it is saved.
    private let actions: SessionActions?

    public init(
        model: ChatViewModel, appName: String, showToolActivity: Bool = true, recorder: RecorderState = .idle,
        focusRequest: Int = 0, voice: VoiceViewModel? = nil, isPage: Bool = false, actions: SessionActions? = nil,
        startCards: StartCardsModel? = nil, openSettings: @escaping (SettingsPane) -> Void = { _ in },
        onRecord: @escaping () -> Void = {}
    ) {
        self.isPage = isPage
        self.actions = actions
        self.openSettings = openSettings
        self.model = model
        self.appName = appName
        self.showToolActivity = showToolActivity
        self.recorder = recorder
        self.onRecord = onRecord
        self.voice = voice
        self.startCards = startCards
        self.focusRequest = focusRequest
        // Everything its first frame needs, known before it draws.
        let spot = model.place.spot(last: model.turns.last?.id)
        _spot = State(initialValue: spot)
        _position = State(initialValue: Self.opening(spot, sent: model.sentQuestion).position)
        _viewportHeight = State(initialValue: model.place.viewportHeight)
        _sentQuestionHeight = State(initialValue: model.sentQuestionHeight)
        _raisedQuestion = State(initialValue: model.sentQuestion)
    }

    @Environment(\.pageLoadDelay) private var loadDelay
    /// The chat's own width, as measured: a narrow one has no room for a pane beside it.
    @State private var widthClass = WidthClass.regular
    private var isNew: Bool { model.context == nil && model.turns.isEmpty && !model.isLoading }

    /// The Mac's centred start. An iPhone's new chat, and one about something (`ChatContext`), start at the bottom.
    private var isLanding: Bool {
        #if os(macOS)
            isNew
        #else
            false
        #endif
    }

    /// The composer takes the keyboard as the chat opens; an iPhone's covers half a saved chat, so only a new one's does.
    private var opensReadyToType: Bool {
        #if os(macOS)
            true
        #else
            isNew
        #endif
    }

    public var body: some View {
        page.measuresWidthClass($widthClass)
            .modifier(ChatSurface(model: model, isPage: isPage, actions: actions, widthClass: widthClass))
            .modifier(PassageLinks(model: model))
            // Only while it shows: a run that ends out of sight stays a new result.
            .task(id: model.run?.status) { await model.noteRunSeen() }
            .sheet(item: $model.pendingAttach) { pending in
                AddFilesSheet(pending, onCancel: { model.pendingAttach = nil }) { keep, pictures in
                    model.confirmAttach(keep: keep, pictures: pictures)
                }
            }
    }

    /// One page from the landing to the conversation: the composer is the same view throughout, so it glides.
    private var page: some View {
        ComposerPage(isDocked: !isLanding, bottomGap: Self.composerGap) {
            ZStack {
                if !model.turns.isEmpty {
                    conversation.transition(model.sentQuestion == nil ? .opacity : firstQuestionRise)
                } else if model.isLoading {
                    // A slow chat: no scroll view yet, so it opens at its latest message.
                    opening
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .motion(Motion.standard, value: model.isLoading)
            // The conversation comes out from the composer's top edge, wherever the composer is; an iPhone's from behind it.
            .clipShape(ComposerPage.Band(bottomInset: belowComposerTop - behindComposer, topOverflow: pageHeight))
            composerColumn
                .background(alignment: .top) {
                    if isLanding {
                        // Stands on the composer's top edge, and is gone before the question passes it.
                        landing
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.bottom, Self.endGap)
                            .frame(height: .zero, alignment: .bottom)
                            .transition(.opacity.animation(Motion.quick))
                    }
                }
                .background(alignment: .bottom) {
                    if let startCards, showsStartCards {
                        // Hangs from the composer's bottom edge, so it never moves the composer.
                        StartCards(model: startCards)
                            .padding(.vertical, Spacing.medium)
                            .frame(height: roomUnderLanding, alignment: .top)
                            .pageColumn()
                            .frame(height: .zero, alignment: .top)
                            .transition(.opacity.animation(Motion.quick))
                    }
                }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .modifier(
            UnderStage(conversation: voice?.conversation, chat: model, openSettings: openSettings)
        )
        .onGeometryChange(for: CGFloat.self) {
            $0.size.height
        } action: {
            pageHeight = $0
        }
        // The first question rises when it is sent; a chat that opens with messages appears in place.
        .animation(
            model.sentQuestion == nil ? nil : Motion.animation(Motion.messageSend, reduceMotion: reduceMotion),
            value: model.turns.isEmpty
        )
        .task {
            // Before the load: a slow one never takes the keyboard back from where it has gone since.
            composerFocused = opensReadyToType
            await model.start()
        }
        .onChange(of: focusRequest) { composerFocused = true }
        #if os(iOS)
            // The reply gets the room the keyboard took.
            .onChange(of: model.sentQuestion) { _, sent in if sent != nil { composerFocused = false } }
        #endif
        .tracksKeyboard($isKeyboardUp)
        .haptic(Haptic.sent, trigger: model.sentQuestion) { $1 != nil }
        .haptic(Haptic.finished, trigger: model.isStreaming) { was, now in was && !now }
        .onDisappear {
            model.stop()
            voice?.leave(model)
        }
    }

    /// The room under the docked composer, also what the conversation keeps clear of it.
    static let composerGap = Spacing.medium
    /// The room between the conversation's end and the composer, as the landing keeps over it.
    private static let endGap = Layout.sectionGap
    /// How far over its end a conversation rests under a sent question: resting on it, SwiftUI follows the reply.
    private static let endSlack = Spacing.large

    /// How much of the conversation's room lies under the composer's top edge: some while it is centred, none once docked.
    private var belowComposerTop: CGFloat {
        ComposerPage.roomUnderComposer(
            pageHeight: pageHeight, composerHeight: composerHeight, bottomGap: Self.composerGap, isDocked: !isLanding)
    }

    /// The suggestions stand aside for the first words typed or said, or a file.
    private var showsStartCards: Bool {
        isLanding && model.draft.isEmpty && model.attachments.isEmpty && voice?.isCapturing(in: model) != true
    }

    /// The page's room under the centred composer.
    private var roomUnderLanding: CGFloat {
        ComposerPage.roomBesideComposer(
            pageHeight: pageHeight, composerHeight: composerHeight, bottomGap: Self.composerGap, isDocked: false)
    }

    /// How far the conversation runs on behind the composer: to the page's bottom on an iPhone, not at all on the Mac.
    private var behindComposer: CGFloat {
        #if os(macOS)
            .zero
        #else
            composerHeight + Self.composerGap
        #endif
    }

    private var composerColumn: some View {
        VStack(spacing: Spacing.small) {
            // A run at work takes no questions yet.
            if model.run?.status.isLive != true {
                if let run = model.run, !model.isRunReplied { RunNotice(run: run) { Task { await model.retryRun() } } }
                ComposerRequest(model: model, openSettings: openSettings)
                ChatComposer(
                    model: model, focused: $composerFocused, recorder: recorder, onRecord: onRecord,
                    openSettings: openSettings, pickerEdge: isLanding ? .bottom : .top, pageHeight: pageHeight,
                    voice: voice)
            }
        }
        .pageColumn()
        .onGeometryChange(for: CGFloat.self) {
            $0.size.height
        } action: {
            composerHeight = $0
        }
    }

    /// The mark and the greeting; the glow sits behind them without taking up room.
    private var landing: some View {
        let voiceUp = voice?.isCapturing(in: model) == true
        let pose = voiceUp ? (reduceMotion ? Motion.Voice.faded : Motion.Voice.chromeAbove) : Motion.Voice.settled
        return VStack(spacing: Spacing.medium) {
            AppMark(size: IconSize.xLarge)
            Text(model.greeting).font(Typography.greeting).multilineTextAlignment(.center)
        }
        .background { LandingGlow() }
        .opacity(pose.opacity)
        .offset(x: pose.x, y: pose.y)
        .animation(
            voiceUp
                ? Motion.Voice.animation(Motion.Voice.fadeOut, reduceMotion: reduceMotion)
                : Motion.Voice.animation(Motion.Voice.fadeIn, reduceMotion: reduceMotion)
                    .delay(Motion.Voice.chromeInBeat),
            value: voiceUp
        )
    }

    /// The conversation still loading: its turns' placeholders, only once the load is slow (docs/UI.md §6).
    private var opening: some View {
        LoadingGate(isLoading: true, delay: loadDelay) { _ in
            PlaceholderRows(.turn, count: Layout.placeholderTurns)
                .padding(.vertical, Spacing.large)
                .pageColumn()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    /// The messages, opening at the latest, older pages arriving above in place; a sent question rises to the top once.
    private var conversation: some View {
        ScrollView {
            // Lazy: only the turns near the view are built, so a long chat sends and scrolls as a short one does.
            LazyVStack(alignment: .leading, spacing: .zero) {
                Group {
                    if model.olderFailed {
                        FailureNote(
                            ReplyWords.olderFailed, action: (SharedCopy.tryAgain, { Task { await model.retryOlder() } })
                        )
                    } else if model.olderPaging.hasMore {
                        LoadingGate(isLoading: model.isLoadingOlder) { show in
                            if show == .placeholder { PlaceholderRows(.turn, count: Layout.placeholderOlderTurns) }
                        }
                    }
                    let voiceLabels = model.voiceLabels
                    let modelChanges = model.modelChanges
                    ForEach(model.turns) { turn in
                        if let label = voiceLabels[turn.id] {
                            TurnLabel(label, systemImage: "waveform").padding(.top, Layout.turnGap)
                        }
                        if let change = modelChanges[turn.id] { TurnLabel(change).padding(.top, Layout.turnGap) }
                        row(turn)
                            .endsContent(turn.id, isLast: turn.id == lastWords)
                            .frame(minHeight: room(after: turn), alignment: .top)
                            // In the row, so a question at the top rests clear of the edge's fade, with nowhere left to go.
                            .padding(.top, turn.isUser ? Layout.sentQuestionTop : Layout.turnGap)
                            .holdsPlace(turn.id)
                    }
                    if let run = model.run, run.status.isLive {
                        HStack(spacing: Spacing.small) {
                            ProgressView().controlSize(.small).frame(width: IconSize.rowGlyph)
                            ShimmerText(RoutinesCopy.headline(run)).font(Typography.callout)
                        }
                        .padding(.top, Layout.turnGap)
                    }
                    if let failure = model.failure {
                        FailureNote(
                            failure.text,
                            action: model.recoveryAction(
                                failure.recovery, retrying: model.turns.last, openSettings: openSettings)
                        )
                        .padding(.top, Layout.turnGap)
                    }
                }
                .rowInColumn()
            }
            .scrollTargetLayout()
            .padding(.bottom, Self.endGap)
            .rowsInColumn()
        }
        // Where it opens is its place's alone: set before it draws, and again once the rows have their real heights.
        .onAppear { Self.opening(spot, sent: model.sentQuestion).scroll(&position) }
        // A reply is never followed: a chat held at its end (as it opens, after ↓) lets go as one starts.
        .onChange(of: model.isStreaming) { _, starts in
            if starts { model.place.here.scroll(&position) }
        }
        // Sent from further up than the rows built, its row isn't there to rise: brought in at the end, it is.
        .onChange(of: model.sentQuestion) { _, question in
            guard let question else { return }
            waitingDistance = nil
            Task { if raisedQuestion != question, !isKeyboardUp { bringIn(question) } }
        }
        // The keyboard has gone and the view has its height: the question that waited rises.
        .onChange(of: isKeyboardUp) { _, isUp in
            guard !isUp, let question = model.sentQuestion else { return }
            Task { raise(question, over: waitingDistance ?? .infinity) }
        }
        .loadsMore(model.olderPaging, edge: .top)
        .scrollEdgeFade(under: behindComposer)
        .onScrollGeometryChange(for: CGFloat.self) {
            $0.containerSize.height
        } action: { _, height in
            viewportHeight = height
        }
        .keepsPlace(model.place, last: model.turns.last?.id)
        .followsEnd($position)
        .outlineRail(outline, position: $position)
    }

    /// The question just sent rises to the top, once, from where it was laid out `distance` below it.
    private func raise(_ question: String, over distance: CGFloat) {
        guard raisedQuestion != question else { return }
        guard !isKeyboardUp else { return waitingDistance = distance }
        raisedQuestion = question
        // Already there: held by the question all the same, so nothing else moves it.
        guard distance > 0, viewportHeight > 0 else { return position.scrollTo(id: question, anchor: .top) }
        guard distance <= viewportHeight else { return bringIn(question) }
        // Once the room under it has been laid out: before, a short reply above leaves nowhere to rise to.
        Task { rise(question, over: distance) }
    }

    /// A question below the view comes to its end at once, then rises as any other.
    private func bringIn(_ question: String) {
        raisedQuestion = question
        position.scrollTo(id: question, anchor: .bottom)
        // Once the jump has been laid out: in one update with it, the rise would cross the whole way.
        Task { rise(question, over: viewportHeight) }
    }

    private func rise(_ question: String, over distance: CGFloat) {
        let move = Motion.messageSend(share: distance / viewportHeight)
        withAnimation(Motion.animation(move, reduceMotion: reduceMotion)) {
            position.scrollTo(id: question, anchor: .top)
        }
    }

    /// Where the conversation opens: a question just sent rests at the top.
    private static func opening(_ spot: PagePlace.Spot, sent question: String?) -> PagePlace.Spot {
        guard case .end = spot, let question else { return spot }
        return .row(question, anchor: .top)
    }

    /// The conversation's outline: the user's questions alone. A question stays the current one while its reply is read.
    private var outline: Outline {
        Outline(
            model.turns.enumerated().compactMap { index, turn in
                guard turn.isUser, !turn.isRunTask else { return nil }
                let title = turn.text.split(whereSeparator: \.isNewline).first?.trimmingCharacters(in: .whitespaces)
                guard let title, !title.isEmpty else { return nil }
                let replies = model.turns[(index + 1)...].prefix { !$0.isUser }
                return Outline.Heading(id: turn.id, level: 1, title: title, body: replies.map(\.id))
            })
    }

    /// A turn, a question or a reply; the question just sent rises to the top once it is laid out.
    @ViewBuilder private func row(_ turn: ChatTurn) -> some View {
        let row = TurnRow(
            turn: turn, isLast: turn.id == model.turns.last?.id, showToolActivity: showToolActivity, model: model,
            openSettings: openSettings
        )
        .equatable()
        .outlineAnchor(turn.id, identified: true)
        if turn.isUser {
            row.onGeometryChange(for: CGRect.self) { [sent = model.sentQuestion] in
                turn.id == sent ? $0.frame(in: .scrollView) : .zero
            } action: { frame in
                guard turn.id == model.sentQuestion else { return }
                sentQuestionHeight = frame.height
                model.sentQuestionHeight = frame.height
                raise(turn.id, over: frame.minY - Layout.sentQuestionTop)
            }
        } else {
            row
        }
    }

    /// The first question leaves the composer's top edge for the top of the view, as every later send does.
    private var firstQuestionRise: AnyTransition {
        guard !reduceMotion else { return .opacity }
        // From where its composer stood: centred on the landing, at the bottom when the chat is about something.
        let room = pageHeight - composerHeight
        #if os(macOS)
            let composerTop = model.context == nil ? room / 2 : room - Self.composerGap
        #else
            let composerTop = room - Self.composerGap
        #endif
        return .asymmetric(insertion: .offset(y: max(composerTop, .zero)), removal: .opacity)
    }

    /// The turn the conversation's words end with; none while a run or a failure stands below it.
    private var lastWords: String? {
        model.failure == nil && model.run?.status.isLive != true ? model.turns.last?.id : nil
    }

    /// The newest turn's least height: a sent question reaches the top with `endSlack` to spare, never the very end.
    private func room(after turn: ChatTurn) -> CGFloat {
        guard let sent = model.sentQuestion, turn.id == model.turns.last?.id else { return 0 }
        let below = viewportHeight - Layout.sentQuestionTop - Self.endGap + Self.endSlack
        return max(turn.id == sent ? below : below - sentQuestionHeight - Layout.turnGap, 0)
    }
}

extension View {
    /// The page's margin round a conversation: inside each row on the iPhone, where a row scrolled to is laid by its edge.
    fileprivate func rowInColumn() -> some View {
        #if os(macOS)
            self
        #else
            pageColumn(alignment: .leading)
        #endif
    }

    fileprivate func rowsInColumn() -> some View {
        #if os(macOS)
            pageColumn()
        #else
            self
        #endif
    }
}

extension ChatViewModel {
    /// What a failure offers, as its button: the chat offers to open Settings or to ask again; nothing else.
    func recoveryAction(
        _ recovery: Recovery, retrying reply: ChatTurn?, openSettings: @escaping (SettingsPane) -> Void
    ) -> (title: String, run: () -> Void)? {
        guard let title = ReplyWords.recoveryTitle(recovery), recovery != .retry || canAskNow else { return nil }
        return (
            title,
            {
                switch recovery {
                case .openSettings(let pane): openSettings(pane)
                case .retry: if let reply { self.retry(reply) }
                default: break
                }
            }
        )
    }
}

#Preview("Chat: conversation", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight))
{
    ChatView(model: ChatViewModel(client: MockClient.demo(), sessionId: "chat-launch"), appName: "App")
}

#Preview("Chat: landing", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    ChatView(model: ChatViewModel(client: MockClient.demo()), appName: "App")
}

#Preview("Chat: Ask panel", traits: .fixedLayout(width: Layout.paneWidth, height: Layout.previewWindowHeight)) {
    let context = ChatContext.meeting(id: "meeting-standup", title: "Weekly standup")
    ChatView(model: ChatViewModel(client: MockClient.demo(), context: context), appName: "App").dotGround()
}

/// The chat's own area, cleared for a voice conversation's full view and back again; the window round it never moves.
private struct UnderStage: ViewModifier {
    let conversation: ConversationViewModel?
    let chat: ChatViewModel
    let openSettings: (SettingsPane) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var isUp: Bool { conversation?.isOn(in: chat) == true && conversation?.isFull == true }

    func body(content: Content) -> some View {
        content
            .opacity(isUp ? 0 : 1)
            // Unseen, it takes no keys either: Esc is the full view's.
            .disabled(isUp)
            .accessibilityHidden(isUp)
            .overlay {
                if isUp, let conversation {
                    ConversationStage(conversation: conversation, chat: chat, openSettings: openSettings)
                        .transition(.opacity)
                }
            }
            .animation(Motion.animation(Motion.Voice.stage, reduceMotion: reduceMotion), value: isUp)
    }
}

/// Opens an answer's links to passages at their place; any other link opens as the system does. A modifier of its own,
/// so a reply streaming in never sets the action again.
private struct PassageLinks: ViewModifier {
    let model: ChatViewModel
    @Environment(\.openDestination) private var openDestination

    func body(content: Content) -> some View {
        content.environment(
            \.openURL,
            OpenURLAction { url in
                guard let key = PassageLink.key(of: url) else { return .systemAction }
                Task {
                    if let source = await model.findPassage(key), let place = source.openings.first?.destination {
                        openDestination(place)
                    }
                }
                return .handled
            })
    }
}

/// A chat page's chrome: its ⋯ menu once it is saved, and its artifacts in the side pane; an Ask panel has none.
private struct ChatSurface: ViewModifier {
    let model: ChatViewModel
    let isPage: Bool
    let actions: SessionActions?
    let widthClass: WidthClass
    /// The arrivals already answered, so one answered is not answered again when the chat comes back on screen.
    @State private var answered: Int
    @Environment(\.sidePane) private var sidePane
    @Environment(\.horizontalSizeClass) private var sizeClass

    init(model: ChatViewModel, isPage: Bool, actions: SessionActions?, widthClass: WidthClass) {
        self.model = model
        self.isPage = isPage
        self.actions = actions
        self.widthClass = widthClass
        _answered = State(initialValue: model.artifacts.arrivals)
    }

    private var artifacts: ArtifactViewModel { model.artifacts }

    /// A result's own line; else, where the composer has only the model's logo, the model's name.
    private var subtitle: String? {
        if let run = model.run { return RoutinesCopy.resultSubtitle(run) }
        return sizeClass == .compact ? model.modelName : nil
    }

    /// A result says when it ran and what waits, and stops while it runs; every chat offers its artifacts.
    private var surface: PageSurface {
        let isRunning = model.run?.status.isLive == true
        return PageSurface(
            subtitle: subtitle,
            actions: isRunning ? [SurfaceAction(Self.stop, title: RoutinesCopy.stop, systemImage: "stop")] : [],
            pane: artifacts.list.isEmpty ? [] : [.artifacts])
    }

    private static let stop = "stopRun"

    /// A reply just made an artifact and the page has offered its pane, in whichever order the two happened.
    private var hasArrival: Bool {
        artifacts.arrivals != answered && sidePane?.offered.contains(.artifacts) == true
    }

    func body(content: Content) -> some View {
        // Never chosen by `actions`: they come while the first question rises, and a new branch rebuilds the whole chat.
        if isPage {
            content.pageSurface(
                surface, perform: { if $0 == .action(Self.stop) { Task { await model.stopRun() } } },
                accessory: actions.map(ChatMenu.init)
            )
            // An artifact a reply just made opens the pane on it, where there is room.
            .onChange(of: hasArrival) {
                guard hasArrival else { return }
                answered = artifacts.arrivals
                if widthClass == .regular { sidePane?.show(.artifacts) }
            }
        } else {
            content
        }
    }
}

/// A saved chat's ⋯ menu.
private struct ChatMenu: View {
    let actions: SessionActions

    var body: some View {
        Menu {
            actions
        } label: {
            Label(SharedCopy.chatActions, systemImage: "ellipsis")
        }
        .menuIndicator(.hidden)
        .help(SharedCopy.chatActions)
    }
}
