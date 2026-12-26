import SwiftUI

/// A voice conversation's full view: its turns held to the bottom, over the form and its buttons.
public struct VoiceStage<Line: Equatable, Turns: View, Asked: View>: View {
    private let stage: HorizonView.Stage
    private let levels: HorizonLevels
    private let label: String
    private let actions: [VoicePill.Action]
    private let onClose: () -> Void
    private let lines: [Line]
    private let turns: Turns
    private let asked: Asked
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The form has grown to its place.
    @State private var isUp = false

    /// `label`: what the form shows, said under it; `actions`: the buttons under that; `onClose`: Esc;
    /// `lines`: what `turns` draws, whose every change glides; `asked`: what waits for an answer, over the form.
    public init(
        stage: HorizonView.Stage, levels: HorizonLevels, label: String, actions: [VoicePill.Action],
        onClose: @escaping () -> Void, lines: [Line], @ViewBuilder turns: () -> Turns,
        @ViewBuilder asked: () -> Asked
    ) {
        self.stage = stage
        self.levels = levels
        self.label = label
        self.actions = actions
        self.onClose = onClose
        self.lines = lines
        self.turns = turns()
        self.asked = asked()
    }

    public var body: some View {
        VStack(spacing: Spacing.large) {
            spoken
            asked.pageColumn()
            controls
        }
        .padding(.bottom, Layout.sectionGap)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background {
            // Esc closes the view; the conversation goes on in the chat.
            Button(action: onClose) { EmptyView() }
                .buttonStyle(.plain)
                .keyboardShortcut(.cancelAction)
                .accessibilityHidden(true)
        }
    }

    /// Fixed: older turns leave through the top's fade, and new lines push the rest up in one glide.
    private var spoken: some View {
        Color.clear.overlay(alignment: .bottom) {
            VStack(alignment: .leading, spacing: Layout.turnGap) { turns }
                // Words appear as they are said; only their place moves.
                .contentTransition(.identity)
                .fixedSize(horizontal: false, vertical: true)
                .pageColumn()
        }
        .clipped()
        // Round the whole view, so where the turns are held moves with them.
        .animation(Motion.animation(Motion.Voice.stageLine, reduceMotion: reduceMotion), value: lines)
        .mask {
            VStack(spacing: .zero) {
                LinearGradient(colors: [.clear, Palette.primaryText], startPoint: .top, endPoint: .bottom)
                    .frame(height: Layout.voiceStageFade)
                Palette.primaryText
            }
        }
    }

    private var controls: some View {
        VStack(spacing: Spacing.medium) {
            HorizonView(stage: stage, levels: levels, label: label, folds: true, scale: Horizon.Fold.fullScale)
                .frame(maxWidth: Layout.voiceStageForm)
            Text(label)
                .font(Typography.callout)
                .foregroundStyle(Palette.secondaryText)
                .contentTransition(.opacity)
                .motion(Motion.standard, value: label)
                // The form says it to VoiceOver.
                .accessibilityHidden(true)
            HStack(spacing: Spacing.large) {
                ForEach(actions.indices, id: \.self) { VoicePill.button(actions[$0]) }
            }
        }
        .scaleEffect(isUp || reduceMotion ? 1 : Motion.Voice.stageHidden.scale, anchor: .bottom)
        .onAppear {
            withAnimation(Motion.animation(Motion.Voice.stage, reduceMotion: reduceMotion)) { isUp = true }
        }
        .padding(.horizontal, Spacing.large)
    }
}

#Preview("Voice stage", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    VoiceStage(
        stage: .thinking, levels: HorizonLevels(), label: "Thinking",
        actions: [
            .init(systemImage: "mic", role: .secondary, help: "Mute") {},
            .init(systemImage: "text.bubble", role: .secondary, help: "Show the chat") {},
            .init(systemImage: "xmark", role: .cancel, help: "End") {},
        ], onClose: {}, lines: ["launch"]
    ) {
        Text("What did we decide about the launch?")
        Text("It moved to Friday. Maya asked for one more day of testing.")
    } asked: {
        EmptyView()
    }
    .background(Palette.page)
    .motionStill(true)
}
