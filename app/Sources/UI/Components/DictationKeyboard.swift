#if os(iOS)
    import SwiftUI
    import UIKit

    /// The iPhone's keyboard: the line that starts a dictation over the keys, or the dictation in their place.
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

        public enum Key: Equatable, Sendable {
            case dictate, cancel, done
            /// A character as its page has it; `KeyTyping` knows its case.
            case type(String)
            case space, delete, newLine, shift
            case page(KeyTyping.Page)
        }

        private let stage: Stage
        private let label: String
        private let note: String?
        private let heard: (committed: String, tentative: String)
        private let levels: HorizonLevels
        private let typing: KeyTyping
        private let words: Words
        private let onKey: (Key) -> Void
        /// Weak: it holds this view.
        private weak var switcher: UIInputViewController?

        /// `typing`: what the keys type next; `note`: said in the place of the line that starts a dictation; `heard`: the
        /// words so far, none from a model that can't write live; `switcher`: what goes to the next keyboard, where iOS
        /// asks this one to.
        public init(
            stage: Stage, label: String, typing: KeyTyping, note: String? = nil,
            heard: (committed: String, tentative: String) = ("", ""), levels: HorizonLevels, words: Words,
            switcher: UIInputViewController? = nil, onKey: @escaping (Key) -> Void
        ) {
            self.stage = stage
            self.label = label
            self.typing = typing
            self.note = note
            self.heard = heard
            self.levels = levels
            self.words = words
            self.onKey = onKey
            self.switcher = switcher
        }

        public var body: some View {
            VStack(spacing: .zero) {
                // Stays under the dictation it started, so its ship flies on.
                LaunchLine(title: words.dictate, note: note, isOpen: !isReady) { onKey(.dictate) }
                KeyRows(typing: typing, words: words, switcher: switcher, onKey: onKey).opacity(isReady ? 1 : 0)
            }
            .allowsHitTesting(isReady)
            .accessibilityHidden(!isReady)
            // Over the keys, so the height never changes and what is being written in never moves.
            .overlay {
                if case .dictating(let phase, let since) = stage {
                    dictation(phase, since: since).transition(.opacity)
                }
            }
            .motion(Motion.emphasized, value: isReady)
            .padding(.vertical, Spacing.xSmall)
        }

        private var isReady: Bool { stage == .ready }

        private func dictation(_ phase: VoicePill.Phase, since: Date) -> some View {
            VStack(spacing: Spacing.snug) {
                Group {
                    if (heard.committed + heard.tentative).isEmpty { standing(phase, since: since) } else { live }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                DictationBar(
                    phase: phase, levels: levels, label: label, words: (words.cancel, words.done),
                    onCancel: { onKey(.cancel) }, onDone: { onKey(.done) })
            }
            .padding(Spacing.large)
        }

        /// What is heard, from the top; once it fills the keyboard, its end stays in view.
        private var live: some View {
            let tentative = Text(verbatim: heard.tentative).foregroundStyle(Palette.secondaryText)
            return ScrollView {
                Text("\(Text(verbatim: heard.committed))\(tentative)")
                    .font(Typography.body)
                    .foregroundStyle(Palette.primaryText)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityAddTraits(.updatesFrequently)
            }
            .defaultScrollAnchor(.bottom, for: .initialOffset)
            .defaultScrollAnchor(.bottom, for: .sizeChanges)
            .scrollBounceBehavior(.basedOnSize)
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
    }

    #Preview("Dictation keyboard") {
        let words = DictationKeyboard.Words(
            dictate: "Dictate", cancel: "Cancel", done: "Done", space: "space", delete: "Delete", newLine: "return")
        let levels = HorizonLevels([-16, -22, -30])
        let start = {
            var typing = KeyTyping()
            typing.follow("", capitals: .sentences)
            return typing
        }()
        ScrollView {
            VStack(spacing: Spacing.large) {
                DictationKeyboard(stage: .ready, label: "Ready", typing: start, levels: levels, words: words) { _ in }
                DictationKeyboard(
                    stage: .dictating(.recording, since: .now), label: "Listening", typing: KeyTyping(),
                    heard: ("Could you book the small room for the review, and ", "ask for a second"), levels: levels,
                    words: words
                ) { _ in }
                DictationKeyboard(
                    stage: .ready, label: "Ready", typing: KeyTyping(),
                    note: "To dictate, allow Full Access in Settings", levels: levels, words: words
                ) { _ in }
            }
        }
        .background(Palette.layer2)
    }
#endif
