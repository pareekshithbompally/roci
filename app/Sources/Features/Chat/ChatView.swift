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
    /// Dictation in the composer; nil hides the mic.
    private let voice: VoiceViewModel?
    /// Each change focuses the composer (⌘L).
    private let focusRequest: Int
    @FocusState private var composerFocused: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// Where the conversation is scrolled; it opens at its end.
    @State private var position = ScrollPosition(idType: String.self, edge: .bottom)
    @State private var isAtEnd = true

    public init(
        model: ChatViewModel, appName: String, showToolActivity: Bool = true, recorder: RecorderState = .idle,
        focusRequest: Int = 0, voice: VoiceViewModel? = nil, onRecord: @escaping () -> Void = {}
    ) {
        self.model = model
        self.appName = appName
        self.showToolActivity = showToolActivity
        self.recorder = recorder
        self.onRecord = onRecord
        self.voice = voice
        self.focusRequest = focusRequest
    }

    private var isLanding: Bool { model.turns.isEmpty && !model.isLoading }

    public var body: some View {
        Group {
            if isLanding {
                landingPage
            } else {
                VStack(spacing: 0) {
                    conversation
                    composerColumn.padding(.bottom, Spacing.medium)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .motion(Motion.emphasized, value: isLanding)
        .task {
            await model.start()
            composerFocused = true
        }
        .onChange(of: focusRequest) { composerFocused = true }
        .onDisappear { model.stop() }
    }

    /// The composer centred in the page, horizontally and vertically; the mark and greeting sit above it without moving
    /// it.
    private var landingPage: some View {
        composerColumn
            .overlay(alignment: .top) {
                landing
                    .alignmentGuide(.top) { $0[.bottom] + Layout.sectionGap }
                    .fixedSize()
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var composerColumn: some View {
        VStack(spacing: Spacing.small) {
            approvals
            ChatComposer(
                model: model, focused: $composerFocused, recorder: recorder, onRecord: onRecord, voice: voice)
        }
        .frame(maxWidth: Layout.chatColumn)
        .padding(.horizontal, Spacing.large)
    }

    /// The mark and greeting; the glow sits behind them without taking up room. They step up and away while the voice
    /// pill is up, and trail back in once it has handed the composer back.
    private var landing: some View {
        let voiceUp = voice?.isActive == true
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
        .transition(.opacity)
    }

    /// The messages. Opening a chat lands at its end, and a new message (the question, then its reply) glides there
    /// once; after that the reader scrolls freely: a streaming reply is never followed, and a button jumps back to the
    /// end whenever the view is above it.
    private var conversation: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Layout.turnGap) {
                ForEach(model.turns) { turn in
                    MessageView(
                        turn: turn, suggestions: turn.id == model.turns.last?.id ? model.suggestions : [], model: model,
                        showToolActivity: showToolActivity)
                }
                if let failure = model.failure { failureView(failure) }
            }
            .frame(maxWidth: Layout.chatColumn)
            .padding(.horizontal, Spacing.large)
            .padding(.vertical, Spacing.large)
            .frame(maxWidth: .infinity)
            .loading(model.isLoading)
        }
        .scrollPosition($position)
        .defaultScrollAnchor(.bottom)
        .scrollEdgeFade(top: Layout.pageScrollFade, bottom: Layout.scrollFade)
        .onScrollGeometryChange(for: Bool.self) { geometry in
            geometry.visibleRect.maxY >= geometry.contentSize.height - Layout.atBottomTolerance
        } action: { _, atEnd in
            isAtEnd = atEnd
        }
        .onChange(of: model.turns.count) { before, _ in
            // A chat that just loaded is already at its end; a message added to it glides there.
            guard before > 0 else { return }
            scrollToEnd()
        }
        .overlay(alignment: .bottom) {
            if !isAtEnd {
                RoundButton(
                    systemImage: "arrow.down", tint: Palette.primaryText, filled: true,
                    help: String(localized: "Scroll to bottom"), action: scrollToEnd
                )
                .padding(.bottom, Spacing.medium)
                .transition(.opacity)
            }
        }
        .motion(Motion.quick, value: isAtEnd)
    }

    private func scrollToEnd() {
        withAnimation(Motion.animation(Motion.standard, reduceMotion: reduceMotion)) {
            position.scrollTo(edge: .bottom)
        }
    }

    @ViewBuilder private var approvals: some View {
        if let request = model.mcpApprovals.first {
            McpApprovalBanner(request: request, waiting: model.mcpApprovals.count - 1) { decision in
                Task { await model.answer(request, decision: decision) }
            }
        }
        ForEach(model.approvals, id: \.approvalId) { request in
            ApprovalCard(request: request) { approved, edited in
                Task { await model.answer(request, approved: approved, editedText: edited) }
            }
        }
    }

    private func failureView(_ failure: ClientError) -> some View {
        Label(failure.text, systemImage: failure.isSetupPrompt ? "gearshape" : "exclamationmark.triangle")
            .font(Typography.body)
            .foregroundStyle(failure.isSetupPrompt ? Palette.secondaryText : Palette.failure)
    }
}

#Preview("Chat: conversation", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight))
{
    ChatView(model: ChatViewModel(client: MockClient.demo(), sessionId: "chat-launch"), appName: "App")
}

#Preview("Chat: landing", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    ChatView(model: ChatViewModel(client: MockClient.demo()), appName: "App")
}
