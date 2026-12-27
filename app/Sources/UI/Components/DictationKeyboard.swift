#if os(iOS)
    import SwiftUI
    import UIKit

    /// What a press on the iPhone's keyboard asks for. Places are in letter keys across and rows down from the first key.
    public enum KeyboardKey: Equatable, Sendable {
        case dictate, cancel, done
        /// A character as its page has it (`KeyTyping` knows its case), and where the finger landed.
        case type(String, at: SIMD2<Double>)
        /// A finger's path over the letters.
        case swipe([SIMD2<Double>])
        /// A suggestion, by its place in the line.
        case pick(Int)
        case space, delete, newLine, shift
        case page(KeyTyping.Page)
    }

    /// The iPhone's keyboard, as tall as iOS's own: the line that starts a dictation over the keys, or the dictation in their place.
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

        private let stage: Stage
        private let label: String
        private let note: String?
        private let levels: HorizonLevels
        private let face: KeyTyping.Face
        private let suggestions: [SuggestionLine.Word]?
        private let words: Words
        private let onKey: (KeyboardKey) -> Void
        /// Weak: it holds this view.
        private weak var switcher: UIInputViewController?
        @Environment(\.verticalSizeClass) private var sizeClass

        /// `face`: what the keys show; `suggestions`: beside the ship, nil in an empty text; `note`: said in the
        /// place of the line that starts a dictation; `switcher`: what goes to the next keyboard, where iOS asks this one to.
        public init(
            stage: Stage, label: String, face: KeyTyping.Face, suggestions: [SuggestionLine.Word]? = nil,
            note: String? = nil, levels: HorizonLevels, words: Words,
            switcher: UIInputViewController? = nil, onKey: @escaping (KeyboardKey) -> Void
        ) {
            self.stage = stage
            self.label = label
            self.face = face
            self.suggestions = note == nil ? suggestions : nil
            self.note = note
            self.levels = levels
            self.words = words
            self.onKey = onKey
            self.switcher = switcher
        }

        /// How tall it is, for iOS to know before it shows; `width`: the screen's; `hasSwitchKey`: iOS asks it for a key to
        /// the next keyboard.
        public static func height(width: CGFloat, isTurned: Bool, hasSwitchKey: Bool) -> CGFloat {
            KeyboardMetrics.find(width: width, isTurned: isTurned, hasHomeButton: hasSwitchKey).height
        }

        /// Fills what it is given, which is `height` tall.
        public var body: some View {
            GeometryReader { space in board(width: space.size.width) }
        }

        private func board(width: CGFloat) -> some View {
            let metrics = KeyboardMetrics.find(
                width: width, isTurned: sizeClass == .compact, hasHomeButton: switcher != nil)
            return VStack(spacing: .zero) {
                HStack(spacing: .zero) {
                    if let suggestions {
                        SuggestionLine(suggestions) { onKey(.pick($0)) }.opacity(isReady ? 1 : 0)
                    }
                    // Stays under the dictation it started, so its ship flies on.
                    LaunchLine(title: words.dictate, note: note, isOpen: !isReady, isNarrow: suggestions != nil) {
                        onKey(.dictate)
                    }
                }
                .frame(height: metrics.bar)
                .padding(.bottom, metrics.barGap)
                KeyRows(
                    layout: KeyLayout(
                        face: face, words: words, width: width, metrics: metrics, hasGlobe: switcher != nil),
                    metrics: metrics, canSwipe: face.page == .letters, switcher: switcher, onKey: onKey
                )
                .frame(height: metrics.keysHeight)
                .opacity(isReady ? 1 : 0)
            }
            .frame(maxWidth: .infinity)
            .allowsHitTesting(isReady)
            .accessibilityHidden(!isReady)
            // Over the keys, so the height never changes and what is being written in never moves.
            .overlay {
                if case .dictating(let phase, let since) = stage {
                    dictation(phase, since: since).transition(.opacity)
                }
            }
            .motion(Motion.emphasized, value: isReady)
        }

        private var isReady: Bool { stage == .ready }

        private func dictation(_ phase: VoicePill.Phase, since: Date) -> some View {
            VStack(spacing: Spacing.snug) {
                standing(phase, since: since)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                DictationBar(
                    phase: phase, levels: levels, label: label, words: (words.cancel, words.done),
                    onCancel: { onKey(.cancel) }, onDone: { onKey(.done) })
            }
            .padding(Spacing.large)
        }

        /// What it is doing, and for how long it has listened.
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
        ScrollView {
            VStack(spacing: Spacing.large) {
                Group {
                    DictationKeyboard(stage: .ready, label: "Ready", face: .init(), levels: levels, words: words) { _ in
                    }
                    DictationKeyboard(
                        stage: .ready, label: "Ready", face: .init(),
                        suggestions: [
                            .init("teh", isTyped: true), .init("the", isChosen: true), .init("then"),
                        ], levels: levels, words: words
                    ) { _ in }
                    DictationKeyboard(
                        stage: .dictating(.recording, since: .now), label: "Listening", face: .init(),
                        levels: levels, words: words
                    ) { _ in }
                    DictationKeyboard(
                        stage: .ready, label: "Ready", face: .init(),
                        note: "To dictate, allow Full Access in Settings", levels: levels, words: words
                    ) { _ in }
                }
                .frame(
                    height: DictationKeyboard.height(
                        width: Layout.previewPaneWidth, isTurned: false, hasSwitchKey: false))
            }
        }
        .background(Palette.layer2)
    }
#endif
