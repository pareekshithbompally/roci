#if os(iOS)
    import SwiftUI

    /// A dictation under way on the iPhone, in Roci and in its keyboard: Cancel, the voice's own line, Done.
    public struct DictationBar: View {
        private let phase: VoicePill.Phase
        private let levels: HorizonLevels
        private let label: String
        private let words: (cancel: String, done: String)
        private let onCancel: () -> Void
        private let onDone: () -> Void

        public init(
            phase: VoicePill.Phase, levels: HorizonLevels, label: String, words: (cancel: String, done: String),
            onCancel: @escaping () -> Void, onDone: @escaping () -> Void
        ) {
            self.phase = phase
            self.levels = levels
            self.label = label
            self.words = words
            self.onCancel = onCancel
            self.onDone = onDone
        }

        public var body: some View {
            HStack(spacing: Spacing.medium) {
                RoundButton(systemImage: "xmark", role: .quiet, size: .bar, help: words.cancel, action: onCancel)
                HorizonView(stage: HorizonView.Stage(phase), levels: levels, label: label)
                    .frame(maxWidth: .infinity)
                RoundButton(systemImage: "checkmark", role: .primary, size: .bar, help: words.done, action: onDone)
                    .disabled(phase != .starting && phase != .recording)
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
        }
    }

    #Preview("Dictation bars") {
        VStack(spacing: Spacing.large) {
            DictationBar(
                phase: .recording, levels: HorizonLevels([-16, -22, -30]), label: "Recording",
                words: ("Cancel", "Done"), onCancel: {}, onDone: {})
            DictationBar(
                phase: .transcribing, levels: HorizonLevels(), label: "Transcribing", words: ("Cancel", "Done"),
                onCancel: {}, onDone: {})
        }
        .padding(Spacing.large)
        .background(Palette.page)
    }
#endif
