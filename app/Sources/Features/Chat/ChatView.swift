import Client
import SwiftUI
import UI

/// A chat: the conversation, the approvals waiting, and the composer.
public struct ChatView: View {
    @Bindable private var model: ChatViewModel
    private let showToolActivity: Bool
    @FocusState private var composerFocused: Bool

    public init(model: ChatViewModel, showToolActivity: Bool = true) {
        self.model = model
        self.showToolActivity = showToolActivity
    }

    public var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: Spacing.xLarge) {
                        if model.turns.isEmpty, !model.isLoading {
                            ContentUnavailableView(
                                "Start a conversation", systemImage: "bubble.left.and.text.bubble.right"
                            )
                            .padding(.top, 120)
                        }
                        ForEach(model.turns) { turn in
                            MessageView(turn: turn, showToolActivity: showToolActivity).id(turn.id)
                        }
                        if let failure = model.failure { failureView(failure) }
                        if !model.suggestions.isEmpty { suggestions }
                    }
                    .frame(maxWidth: 760)
                    .padding(Spacing.xLarge)
                    .frame(maxWidth: .infinity)
                }
                .defaultScrollAnchor(.bottom)
                .onChange(of: model.turns.count) { proxy.scrollTo(model.turns.last?.id, anchor: .bottom) }
            }
            VStack(spacing: Spacing.small) {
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
                ChatComposer(model: model, focused: $composerFocused)
            }
            .frame(maxWidth: 760)
            .padding(Spacing.large)
        }
        .navigationTitle(model.title.isEmpty ? String(localized: "New Chat") : model.title)
        .task {
            await model.start()
            composerFocused = true
        }
        .onDisappear { model.stop() }
    }

    private var suggestions: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            ForEach(model.suggestions, id: \.self) { suggestion in
                Button {
                    model.send(suggestion: suggestion)
                } label: {
                    Label(suggestion, systemImage: "arrow.turn.down.right")
                }
                .buttonStyle(.borderless)
            }
        }
    }

    private func failureView(_ failure: ClientError) -> some View {
        Label(failure.text, systemImage: failure.isSetupPrompt ? "gearshape" : "exclamationmark.triangle")
            .foregroundStyle(failure.isSetupPrompt ? Palette.secondaryText : Palette.failure)
    }
}
