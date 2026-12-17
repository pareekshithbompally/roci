import Client
import SwiftUI
import UI

/// A chat. Empty, it is the landing page: the glow, the mark, a greeting and the composer, centred. Once it has
/// messages the composer glides to the bottom under the conversation.
public struct ChatView: View {
    @Bindable private var model: ChatViewModel
    private let appName: String
    private let showToolActivity: Bool
    private let recorder: RecorderState
    private let onRecord: () -> Void
    private let openSettings: (SettingsPane) -> Void
    /// Dictation in the composer; nil hides the mic.
    private let voice: VoiceViewModel?
    /// Each change focuses the composer (⌘L).
    private let focusRequest: Int
    @FocusState private var composerFocused: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Where the conversation is scrolled: by the reader, the jump-to-end button, and once per question sent.
    @State private var position: ScrollPosition
    /// Where the conversation opens.
    @State private var spot: PagePlace.Spot
    /// The conversation's visible height and the sent question's height: the newest turn's room is made from them.
    /// Neither changes while a reply streams.
    @State private var viewportHeight: CGFloat
    @State private var sentQuestionHeight: CGFloat
    /// The sent question that has risen: each does once.
    @State private var raisedQuestion: String?
    /// The chat's whole height: with the composer's, how far the first question rises.
    @State private var pageHeight: CGFloat = 0
    /// The composer's height, so the first question can rise from its edge as later ones are pushed from it.
    @State private var composerHeight: CGFloat = 0
    /// A saved chat's own Rename and Delete, on its page's ⋯; none in an Ask panel.
    private let actions: SessionActions?

    public init(
        model: ChatViewModel, appName: String, showToolActivity: Bool = true, recorder: RecorderState = .idle,
        focusRequest: Int = 0, voice: VoiceViewModel? = nil, actions: SessionActions? = nil,
        widthClass: WidthClass = .regular, openSettings: @escaping (SettingsPane) -> Void = { _ in },
        onRecord: @escaping () -> Void = {}
    ) {
        self.actions = actions
        self.openSettings = openSettings
        self.model = model
        self.appName = appName
        self.showToolActivity = showToolActivity
        self.recorder = recorder
        self.onRecord = onRecord
        self.voice = voice
        self.focusRequest = focusRequest
        // Everything its first frame needs, known before it draws.
        _widthClass = State(initialValue: widthClass)
        let spot = model.place.spot(last: model.turns.last?.id)
        _spot = State(initialValue: spot)
        _position = State(initialValue: Self.opening(spot, sent: model.sentQuestion).position)
        _viewportHeight = State(initialValue: model.place.viewportHeight)
        _sentQuestionHeight = State(initialValue: model.sentQuestionHeight)
        _raisedQuestion = State(initialValue: model.sentQuestion)
    }

    /// The chat's own width class: compact (the side pane, a narrow window) it lays out as on a phone: no landing, the
    /// composer at the bottom, controls as icons.
    @State private var widthClass: WidthClass
    @Environment(\.pageLoadDelay) private var loadDelay
    private var isLanding: Bool { widthClass == .regular && model.turns.isEmpty && !model.isLoading }

    public var body: some View {
        page.measuresWidthClass($widthClass)
            .modifier(ChatSurface(actions: actions))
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
                } else if !isLanding {
                    compactStart
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .motion(Motion.standard, value: model.isLoading)
            // The conversation comes out from the composer's top edge, wherever the composer is: never seen under it.
            // Upward it runs on, under the title bar.
            // A clip, not a mask: a mask redraws the whole conversation off screen on every frame words fade in.
            .clipShape(ComposerPage.Band(bottomInset: belowComposerTop, topOverflow: pageHeight))
            composerColumn
                .background(alignment: .top) {
                    if isLanding {
                        // Stands on the composer's top edge, and is gone before the question passes it.
                        landing
                            .fixedSize()
                            .padding(.bottom, Layout.sectionGap)
                            .frame(height: .zero, alignment: .bottom)
                            .transition(.opacity.animation(Motion.quick))
                    }
                }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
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
            await model.start()
            composerFocused = true
        }
        .onChange(of: focusRequest) { composerFocused = true }
        .onDisappear {
            model.stop()
            voice?.leave(model)
        }
    }

    /// The room under the docked composer, also what the conversation keeps clear of it.
    private static let composerGap = Spacing.medium

    /// How much of the conversation's room lies under the composer's top edge: some while it is centred, none once docked.
    private var belowComposerTop: CGFloat {
        ComposerPage.roomUnderComposer(
            pageHeight: pageHeight, composerHeight: composerHeight, bottomGap: Self.composerGap, isDocked: !isLanding)
    }

    private var composerColumn: some View {
        VStack(spacing: Spacing.small) {
            permission
            ChatComposer(
                model: model, focused: $composerFocused, recorder: recorder, onRecord: onRecord,
                openSettings: openSettings, completionsEdge: isLanding ? .bottom : .top, voice: voice)
        }
        .frame(maxWidth: Layout.chatColumn)
        .padding(.horizontal, widthClass.gutter)
        .onGeometryChange(for: CGFloat.self) {
            $0.size.height
        } action: {
            composerHeight = $0
        }
    }

    /// The mark and greeting; the glow sits behind them without taking up room. They step up and away while dictation
    /// captures, and trail back in once capture has ended (not after the pill's hold).
    private var landing: some View {
        let voiceUp = voice?.isCapturing(in: model) == true
        let pose = voiceUp ? (reduceMotion ? Motion.Voice.faded : Motion.Voice.chromeAbove) : Motion.Voice.settled
        return VStack(spacing: Spacing.medium) {
            AppMark(size: IconSize.xLarge)
            Text(model.greeting).font(Typography.greeting)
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
            PlaceholderRows(.turn)
                .frame(maxWidth: Layout.chatColumn)
                .padding(.horizontal, widthClass.gutter)
                .padding(.vertical, Spacing.large)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    /// A narrow chat before its first message: the mark, and what it is about (a document's Ask) as its chip.
    private var compactStart: some View {
        VStack(spacing: Spacing.medium) {
            AppMark(size: IconSize.xLarge)
            if let scope = model.scope {
                ContextChip(scope.filename, systemImage: SessionSymbol.of(mediaType: scope.mediaType))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    /// The messages, opening at the latest, older pages arriving above in place; a sent question rises to the top once.
    private var conversation: some View {
        ScrollView {
            // Not lazy: guessed row heights, corrected as a question rises, make its motion drag.
            VStack(alignment: .leading, spacing: .zero) {
                if model.olderFailed {
                    FailureNote(
                        ReplyWords.olderFailed, action: (SharedCopy.tryAgain, { Task { await model.retryOlder() } }))
                } else if model.olderPaging.hasMore {
                    LoadingGate(isLoading: model.isLoadingOlder) { show in
                        if show == .placeholder { PlaceholderRows(.turn, count: Layout.placeholderOlderTurns) }
                    }
                }
                ForEach(model.turns) { turn in
                    Group {
                        if turn.isUser {
                            QuestionView(turn: turn, fileStates: model.fileStates, fileProgress: model.fileProgress)
                                .outlineAnchor(turn.id, identified: true)
                                .onGeometryChange(for: CGRect.self) { [sent = model.sentQuestion] in
                                    turn.id == sent ? $0.frame(in: .scrollView) : .zero
                                } action: { frame in
                                    guard turn.id == model.sentQuestion else { return }
                                    sentQuestionHeight = frame.height
                                    model.sentQuestionHeight = frame.height
                                    raise(turn.id, over: frame.minY - Layout.sentQuestionTop)
                                }
                        } else {
                            reply(turn).outlineAnchor(turn.id, identified: true)
                        }
                    }
                    .frame(minHeight: room(after: turn), alignment: .top)
                    // In the row, so a question scrolled to the top rests clear of the edge's fade, with nowhere left to go.
                    .padding(.top, turn.isUser ? Layout.sentQuestionTop : Layout.turnGap)
                    .holdsPlace(turn.id)
                }
                if let failure = model.failure {
                    FailureNote(failure.text, action: recoveryAction(failure.recovery, retrying: model.turns.last))
                        .padding(.top, Layout.turnGap)
                }
            }
            .scrollTargetLayout()
            .frame(maxWidth: Layout.chatColumn)
            .padding(.horizontal, widthClass.gutter)
            .padding(.bottom, Spacing.large)
            .frame(maxWidth: .infinity)
        }
        // Where it opens is its place's alone: set before it draws, and again once the rows have their real heights.
        .onAppear { Self.opening(spot, sent: model.sentQuestion).scroll(&position) }
        .loadsMore(model.olderPaging, edge: .top)
        .scrollEdgeFade()
        .onScrollGeometryChange(for: CGFloat.self) {
            $0.containerSize.height
        } action: { _, height in
            viewportHeight = height
        }
        .keepsPlace(model.place, last: model.turns.last?.id)
        .followsEnd($position)
        .outlineRail(outline, position: $position)
    }

    /// The question just sent rises to the top, once, from where it was laid out `distance` below it; one sent from far up
    /// the chat comes in from the view's lower edge.
    private func raise(_ question: String, over distance: CGFloat) {
        guard raisedQuestion != question else { return }
        raisedQuestion = question
        guard distance > 0, viewportHeight > 0 else { return }
        let rise = {
            let move = Motion.messageSend(share: distance / viewportHeight)
            withAnimation(Motion.animation(move, reduceMotion: reduceMotion)) {
                position.scrollTo(id: question, anchor: .top)
            }
        }
        guard distance > viewportHeight else { return rise() }
        position.scrollTo(id: question, anchor: .bottom)
        // Once the jump has been laid out: in one update with it, the rise would cross the whole way.
        Task { rise() }
    }

    /// Where the conversation opens: a question just sent rests at the top, as the end would be followed while its reply
    /// grows; else `spot`.
    private static func opening(_ spot: PagePlace.Spot, sent question: String?) -> PagePlace.Spot {
        guard case .end = spot, let question else { return spot }
        return .row(question, anchor: .top)
    }

    /// The conversation's outline: the user's questions alone. A question stays the current one while its reply is read.
    private var outline: Outline {
        Outline(
            model.turns.enumerated().compactMap { index, turn in
                guard turn.isUser else { return nil }
                let title = turn.text.split(whereSeparator: \.isNewline).first?.trimmingCharacters(in: .whitespaces)
                guard let title, !title.isEmpty else { return nil }
                let replies = model.turns[(index + 1)...].prefix { !$0.isUser }
                return Outline.Heading(id: turn.id, level: 1, title: title, body: replies.map(\.id))
            })
    }

    private func reply(_ turn: ChatTurn) -> some View {
        ReplyView(
            turn: turn, live: turn.isStreaming ? model.live : nil,
            spoken: model.readingAloud == turn.id ? model.spoken : nil, model: model.replyModel(of: turn),
            suggestions: turn.id == model.turns.last?.id ? model.suggestions : [],
            readAloud: readAloud(of: turn), showToolActivity: showToolActivity, fileURL: model.fileURL(path:),
            isOpen: { step in openBinding(turn: turn, step: step) },
            proposalAnswer: { model.proposalAnswers[ChatViewModel.stepKey(turn: turn.id, step: $0)] },
            onAnswer: { callId, approved, text in
                Task { await model.answer(callId, of: turn, approved: approved, editedText: text) }
            },
            onReadAloud: { model.toggleReadAloud(turn) }, onSuggestion: model.send(suggestion:),
            onContinue: turn.id == model.turns.last?.id ? { model.send(suggestion: ReplyWords.continueRequest) } : nil,
            recoveryAction: { recovery in recoveryAction(recovery, retrying: turn) }
        )
        .environment(\.toolsAwaitingApproval, turn.isStreaming ? model.toolsAwaitingApproval : [])
    }

    private func readAloud(of turn: ChatTurn) -> ReplyActionBar.ReadAloudState {
        guard model.readingAloud == turn.id else { return .idle }
        return model.preparingSpeech ? .preparing : .speaking
    }

    /// A work section's open state, kept by the chat so it outlives the reply's view.
    private func openBinding(turn: ChatTurn, step: String) -> Binding<Bool> {
        let key = ChatViewModel.stepKey(turn: turn.id, step: step)
        return Binding(
            get: { model.openThoughts.contains(key) },
            set: { open in
                if open { model.openThoughts.insert(key) } else { model.openThoughts.remove(key) }
            })
    }

    /// The first question leaves the composer's top edge for the top of the view, as every later send does (same curve, no
    /// fade), while the composer glides from the middle to the bottom.
    private var firstQuestionRise: AnyTransition {
        guard !reduceMotion else { return .opacity }
        let composerTop = widthClass == .regular ? (pageHeight - composerHeight) / 2 : pageHeight - composerHeight
        return .asymmetric(insertion: .offset(y: max(composerTop, 0)), removal: .opacity)
    }

    /// The newest turn's least height, so the question just sent can rest at the top of the view however short its reply
    /// still is: the view's height less the question and its room above. The column's bottom padding comes on top, so the
    /// view never rests on its end: there, SwiftUI follows what grows. Every other turn takes its own height.
    private func room(after turn: ChatTurn) -> CGFloat {
        guard let sent = model.sentQuestion, turn.id == model.turns.last?.id else { return 0 }
        let below = viewportHeight - Layout.sentQuestionTop
        return max(turn.id == sent ? below : below - sentQuestionHeight - Layout.turnGap, 0)
    }

    /// The MCP tool call waiting for permission: its reply is held until it is answered, so it stays in sight.
    @ViewBuilder private var permission: some View {
        if let request = model.mcpApprovals.first {
            McpApprovalBanner(request: request, waiting: model.mcpApprovals.count - 1) { decision in
                Task { await model.answer(request, decision: decision) }
            }
        }
    }

    /// What a failure offers, as its button: the chat offers to open Settings or to ask again; nothing else.
    private func recoveryAction(_ recovery: Recovery, retrying reply: ChatTurn?) -> (title: String, run: () -> Void)? {
        guard let title = ReplyWords.recoveryTitle(recovery) else { return nil }
        return (
            title,
            {
                switch recovery {
                case .openSettings(let pane): openSettings(pane)
                case .retry: if let reply { model.retry(reply) }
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

/// A chat page's chrome (docs/plans/page-surface.md): its ⋯ menu; a chat in the side pane (no `actions`) has none.
private struct ChatSurface: ViewModifier {
    let actions: SessionActions?

    func body(content: Content) -> some View {
        if let actions {
            content.pageSurface(PageSurface()) { _ in
            } accessory: {
                Menu {
                    actions
                } label: {
                    Label(SharedCopy.chatActions, systemImage: "ellipsis")
                }
                .help(SharedCopy.chatActions)
            }
        } else {
            content
        }
    }
}
