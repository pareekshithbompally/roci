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
        private let isEnabled: Bool
        private let words: Words
        private let onKey: (Key) -> Void
        /// Weak: it holds this view.
        private weak var switcher: UIInputViewController?

        /// `note`: one line over the keys; `isEnabled`: dictating is allowed; `switcher`: what goes to the
        /// next keyboard, where iOS asks this one to.
        public init(
            stage: Stage, label: String, note: String? = nil, isEnabled: Bool = true, words: Words,
            switcher: UIInputViewController? = nil, onKey: @escaping (Key) -> Void
        ) {
            self.stage = stage
            self.label = label
            self.note = note
            self.isEnabled = isEnabled
            self.words = words
            self.onKey = onKey
            self.switcher = switcher
        }

        public var body: some View {
            VStack(spacing: Spacing.small) {
                if let note {
                    Text(note)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .multilineTextAlignment(.center)
                }
                main.frame(maxWidth: .infinity, maxHeight: .infinity)
                HStack(spacing: Spacing.compact) {
                    if let switcher { SwitchKey(switcher).frame(width: Control.medium, height: Control.medium) }
                    key(words.space, .space) { Text(words.space).frame(maxWidth: .infinity) }
                    key(words.delete, .delete) { Image(systemName: "delete.left").frame(width: Control.medium) }
                        .buttonRepeatBehavior(.enabled)
                    key(words.newLine, .newLine) { Image(systemName: "return").frame(width: Control.medium) }
                }
            }
            .padding(Spacing.small)
            .frame(height: Layout.dictationKeyboardHeight)
        }

        @ViewBuilder private var main: some View {
            switch stage {
            case .ready:
                Button {
                    onKey(.dictate)
                } label: {
                    Label {
                        Text(words.dictate).font(Typography.section)
                    } icon: {
                        AppMark(size: IconSize.medium)
                    }
                    .padding(.horizontal, Spacing.xLarge)
                    .frame(height: Control.large)
                }
                .buttonStyle(.glass)
                .disabled(!isEnabled)
            case .dictating(let phase, let since):
                DictationBar(
                    phase: phase, since: since, label: label, words: (words.cancel, words.done),
                    onCancel: { onKey(.cancel) }, onDone: { onKey(.done) }
                )
                .padding(.horizontal, Spacing.small)
            }
        }

        private func key(_ help: String, _ key: Key, @ViewBuilder label: () -> some View) -> some View {
            Button {
                onKey(key)
            } label: {
                label()
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .frame(height: Control.medium)
                    .background(Palette.raised, in: .rect(cornerRadius: Radius.block))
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
        VStack(spacing: Spacing.large) {
            DictationKeyboard(stage: .ready, label: "Ready", words: words) { _ in }
            DictationKeyboard(
                stage: .dictating(.recording, since: .now), label: "Recording", words: words
            ) { _ in }
            DictationKeyboard(
                stage: .ready, label: "Ready", note: "Turn on Allow Full Access in Settings", isEnabled: false,
                words: words
            ) { _ in }
        }
        .background(Palette.layer2)
    }
#endif
