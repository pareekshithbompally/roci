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
    /// Each change focuses the composer (⌘L).
    private let focusRequest: Int
    @FocusState private var composerFocused: Bool

    public init(
        model: ChatViewModel, appName: String, showToolActivity: Bool = true, recorder: RecorderState = .idle,
        focusRequest: Int = 0, onRecord: @escaping () -> Void = {}
    ) {
        self.model = model
        self.appName = appName
        self.showToolActivity = showToolActivity
        self.recorder = recorder
        self.onRecord = onRecord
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
                    composerColumn.padding(.bottom, Layout.sectionGap)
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
            ChatComposer(model: model, focused: $composerFocused, recorder: recorder, onRecord: onRecord)
        }
        .frame(maxWidth: Layout.chatColumn)
        .padding(.horizontal, Spacing.xLarge)
    }

    /// The mark and greeting; the glow sits behind them without taking up room.
    private var landing: some View {
        VStack(spacing: Spacing.medium) {
            AppMark(size: IconSize.xLarge)
            Text(model.greeting).font(Typography.greeting)
        }
        .background { LandingGlow() }
        .transition(.opacity)
    }

    private var conversation: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Layout.turnGap) {
                ForEach(Array(model.turns.enumerated()), id: \.element.id) { index, turn in
                    MessageView(turn: turn, showToolActivity: showToolActivity) { part in
                        openBinding(turn: index, part: part)
                    }
                }
                if let failure = model.failure { failureView(failure) }
                if !model.suggestions.isEmpty { suggestions }
            }
            .frame(maxWidth: Layout.chatColumn)
            .padding(.horizontal, Spacing.xLarge)
            .padding(.vertical, Spacing.xLarge)
            .frame(maxWidth: .infinity)
        }
        .motion(Motion.standard, value: model.isLoading)
        .defaultScrollAnchor(.bottom)
        .defaultScrollAnchor(.bottom, for: .sizeChanges)
        .scrollEdgeFade(top: Layout.pageScrollFade, bottom: Layout.scrollFade)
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

    private func openBinding(turn: Int, part: Int) -> Binding<Bool> {
        let key = ChatViewModel.thoughtKey(turn: turn, part: part)
        return Binding(
            get: { model.openThoughts.contains(key) },
            set: { open in
                if open { model.openThoughts.insert(key) } else { model.openThoughts.remove(key) }
            })
    }

    private var suggestions: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            ForEach(model.suggestions, id: \.self) { suggestion in
                Button {
                    model.send(suggestion: suggestion)
                } label: {
                    Label(suggestion, systemImage: "arrow.turn.down.right")
                        .font(Typography.body)
                        .foregroundStyle(Palette.secondaryText)
                }
                .buttonStyle(.borderless)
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
