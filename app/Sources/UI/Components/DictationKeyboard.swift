#if os(iOS)
    import SwiftUI
    import UIKit

    /// The dictation keyboard: the app's key, or the dictation it started, over the few keys that tidy the words.
    public struct DictationKeyboard: View {
        public enum Stage: Equatable, Sendable {
            case ready
            case dictating(VoicePill.Phase, since: Date)
        }

        /// What the keys say; the caller's copy, never written here.
        public struct Words: Sendable {
            public let dictate: String
            public let cancel: String
            public let done: String
            public let space: String
            public let delete: String
            public let newLine: String

            public init(
                dictate: String, cancel: String, done: String, space: String, delete: String, newLine: String
            ) {
                self.dictate = dictate
                self.cancel = cancel
                self.done = done
                self.space = space
                self.delete = delete
                self.newLine = newLine
            }
        }

        public enum Key: Sendable { case dictate, cancel, done, space, delete, newLine }

        private let stage: Stage
        private let label: String
        private let note: String?
        private let heard: (committed: String, tentative: String)
        private let levels: HorizonLevels
        private let isEnabled: Bool
        private let words: Words
        private let onKey: (Key) -> Void
        /// Weak: it holds this view.
        private weak var switcher: UIInputViewController?
        @ScaledSize(limit: Layout.controlGrowth) private var mainHeight = Layout.dictationKeyboardMain
        @ScaledSize private var twoLines = Typography.bodyLine * 2

        /// `note`: the line under the app's key; `heard`: the words so far, none from a model that can't write live;
        /// `isEnabled`: dictating is allowed; `switcher`: what goes to the next keyboard, where iOS asks this one to.
        public init(
            stage: Stage, label: String, note: String? = nil, heard: (committed: String, tentative: String) = ("", ""),
            levels: HorizonLevels, isEnabled: Bool = true, words: Words, switcher: UIInputViewController? = nil,
            onKey: @escaping (Key) -> Void
        ) {
            self.stage = stage
            self.label = label
            self.note = note
            self.heard = heard
            self.levels = levels
            self.isEnabled = isEnabled
            self.words = words
            self.onKey = onKey
            self.switcher = switcher
        }

        public var body: some View {
            VStack(spacing: Spacing.medium) {
                // The same height whatever it shows, so what is being written in never moves.
                main.frame(maxWidth: .infinity).frame(height: mainHeight)
                HStack(spacing: Spacing.small) {
                    if let switcher { SwitchKey(switcher).frame(width: Control.medium, height: Control.medium) }
                    key(words.space, .space) { Text(words.space).frame(maxWidth: .infinity) }
                    key(words.delete, .delete) { Image(systemName: "delete.left").frame(width: Layout.keyWidth) }
                        .buttonRepeatBehavior(.enabled)
                    key(words.newLine, .newLine) { Image(systemName: "return").frame(width: Layout.keyWidth) }
                }
            }
            .padding(.horizontal, Spacing.large)
            .padding(.top, Spacing.large)
            .padding(.bottom, Spacing.small)
        }

        @ViewBuilder private var main: some View {
            switch stage {
            case .ready:
                VStack(spacing: Spacing.snug) {
                    dictate
                    if let note {
                        Text(note)
                            .font(Typography.callout)
                            .foregroundStyle(Palette.secondaryText)
                            .multilineTextAlignment(.center)
                    }
                }
            case .dictating(let phase, let since):
                VStack(spacing: Spacing.snug) {
                    Group {
                        if (heard.committed + heard.tentative).isEmpty { standing(phase, since: since) } else { live }
                    }
                    .frame(maxWidth: .infinity)
                    .frame(height: twoLines)
                    DictationBar(
                        phase: phase, levels: levels, label: label, words: (words.cancel, words.done),
                        onCancel: { onKey(.cancel) }, onDone: { onKey(.done) })
                }
            }
        }

        private var dictate: some View {
            Button {
                onKey(.dictate)
            } label: {
                Label(words.dictate, systemImage: "mic")
                    .font(Typography.section)
                    .foregroundStyle(isEnabled ? Palette.onAccent : Palette.tertiaryText)
                    .padding(.horizontal, Spacing.xxLarge)
                    .frame(height: Control.large)
                    .background {
                        if isEnabled { Capsule().fill(Palette.copper) } else { Capsule().fill(Palette.fill) }
                    }
                    .contentShape(.capsule)
            }
            .buttonStyle(.plain)
            .disabled(!isEnabled)
        }

        /// The last lines of what is heard, the newest at the end.
        private var live: some View {
            let tentative = Text(verbatim: heard.tentative).foregroundStyle(Palette.secondaryText)
            return Text("\(Text(verbatim: heard.committed))\(tentative)")
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .frame(height: twoLines, alignment: .bottom)
                .clipped()
                .padding(.horizontal, Spacing.xSmall)
                .accessibilityAddTraits(.updatesFrequently)
        }

        /// In the words' place until there are any: what it is doing, and for how long it has listened.
        private func standing(_ phase: VoicePill.Phase, since: Date) -> some View {
            Group {
                if phase == .recording {
                    Text("\(label) · \(Text(since, style: .timer))").monospacedDigit()
                } else {
                    Text(label)
                }
            }
            .font(Typography.callout)
            .foregroundStyle(Palette.secondaryText)
        }

        private func key(_ help: String, _ key: Key, @ViewBuilder label: () -> some View) -> some View {
            Button {
                onKey(key)
            } label: {
                label()
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .frame(height: Control.medium)
                    .background(Palette.raised, in: .capsule)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(help)
        }
    }

    /// iOS's globe: a tap goes to the next keyboard, a hold lists them all, as `UIInputViewController` does it.
    private struct SwitchKey: UIViewRepresentable {
        private weak var switcher: UIInputViewController?

        init(_ switcher: UIInputViewController) {
            self.switcher = switcher
        }

        func makeUIView(context: Context) -> UIButton {
            let button = UIButton(type: .system)
            button.setImage(UIImage(systemName: "globe"), for: .normal)
            button.tintColor = UIColor(Palette.primaryText)
            button.accessibilityLabel = String(localized: "Next keyboard")
            button.addTarget(
                switcher, action: #selector(UIInputViewController.handleInputModeList(from:with:)),
                for: .allTouchEvents)
            return button
        }

        func updateUIView(_ button: UIButton, context: Context) {}
    }

    #Preview("Dictation keyboard") {
        let words = DictationKeyboard.Words(
            dictate: "Dictate", cancel: "Cancel", done: "Done", space: "space", delete: "Delete", newLine: "Return")
        let levels = HorizonLevels([-16, -22, -30])
        VStack(spacing: Spacing.large) {
            DictationKeyboard(
                stage: .ready, label: "Ready", note: "Microphone on until 15:10", levels: levels, words: words
            ) { _ in }
            DictationKeyboard(
                stage: .dictating(.recording, since: .now), label: "Listening",
                heard: ("Could you book the small room for the review, and ", "ask for a second"), levels: levels,
                words: words
            ) { _ in }
            DictationKeyboard(
                stage: .dictating(.recording, since: .now), label: "Listening", levels: levels, words: words
            ) { _ in }
            DictationKeyboard(
                stage: .ready, label: "Ready", note: "Turn on Allow Full Access in Settings", levels: levels,
                isEnabled: false, words: words
            ) { _ in }
        }
        .background(Palette.layer2)
    }
#endif
