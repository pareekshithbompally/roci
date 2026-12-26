#if os(iOS)
    import SwiftUI

    /// A dictation under way on the iPhone, in Roci and in its keyboard: Cancel, what it hears, Done.
    public struct DictationBar: View {
        private let phase: VoicePill.Phase
        private let since: Date
        private let levels: HorizonLevels?
        private let label: String
        private let words: (cancel: String, done: String)
        private let onCancel: () -> Void
        private let onDone: () -> Void

        /// `levels`: the voice's own line; without them (the keyboard can't hear) a waveform and the time stand for it.
        public init(
            phase: VoicePill.Phase, since: Date, levels: HorizonLevels? = nil, label: String,
            words: (cancel: String, done: String), onCancel: @escaping () -> Void, onDone: @escaping () -> Void
        ) {
            self.phase = phase
            self.since = since
            self.levels = levels
            self.label = label
            self.words = words
            self.onCancel = onCancel
            self.onDone = onDone
        }

        public var body: some View {
            HStack(spacing: Spacing.medium) {
                RoundButton(systemImage: "xmark", role: .cancel, help: words.cancel, action: onCancel)
                Group {
                    if let levels {
                        HorizonView(stage: HorizonView.Stage(phase), levels: levels, label: label)
                    } else {
                        clock
                    }
                }
                .frame(maxWidth: .infinity)
                RoundButton(systemImage: "checkmark", role: .primary, help: words.done, action: onDone)
                    .disabled(phase != .starting && phase != .recording)
            }
            .frame(height: Layout.voiceRow)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(label)
        }

        private var clock: some View {
            HStack(spacing: Spacing.small) {
                Image(systemName: "waveform")
                    .symbolActivity(phase == .recording ? .variableColor : .pulse)
                    .foregroundStyle(Palette.accent)
                if phase == .recording {
                    Text(since, style: .timer).font(Typography.monospacedDigits)
                } else {
                    Text(label).font(Typography.body)
                }
            }
            .foregroundStyle(Palette.primaryText)
        }
    }

    #Preview("Dictation bars") {
        VStack(spacing: Spacing.large) {
            DictationBar(
                phase: .recording, since: .now, levels: HorizonLevels([-16, -22, -30]), label: "Recording",
                words: ("Cancel", "Done"), onCancel: {}, onDone: {})
            DictationBar(
                phase: .recording, since: .now, label: "Recording", words: ("Cancel", "Done"), onCancel: {}, onDone: {})
            DictationBar(
                phase: .transcribing, since: .now, label: "Transcribing", words: ("Cancel", "Done"), onCancel: {},
                onDone: {})
        }
        .padding(Spacing.large)
        .background(Palette.page)
    }
#endif
