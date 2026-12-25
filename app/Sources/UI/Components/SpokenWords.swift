import SwiftUI

/// The words being dictated, over the composer's row: plain text on the page, the row's edges their only limits.
public struct SpokenWords: View {
    /// What must be said is said over the row, never in it.
    public enum Notice: Equatable, Sendable {
        /// Over the words: they stopped coming live.
        case liveLost(String)
        /// In the words' place, for a moment: nothing was heard, or it failed.
        case empty(String)
        case failed(String)
    }

    private let given: String
    private let committed: String
    private let tentative: String
    private let isOver: Bool
    private let notice: Notice?
    private let lines: Int
    private let onTextHeight: (CGFloat) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The words' full height and the room they wrap in, measured.
    @State private var textHeight: CGFloat = Typography.proseLineHeight
    @State private var textWidth: CGFloat = .zero
    /// Where the words are scrolled; false `following` while the reader has scrolled back to reread.
    @State private var position = ScrollPosition(edge: .bottom)
    @State private var following = true
    @State private var resuming: Task<Void, Never>?

    /// `given`: the start of `committed`, typed before; `isOver`: the speaking has stopped; past `lines` they scroll;
    /// `onTextHeight`: how much of the words shows, as it changes.
    public init(
        given: String = "", committed: String, tentative: String, isOver: Bool, notice: Notice? = nil,
        lines: Int = Motion.Voice.liveTextLines, onTextHeight: @escaping (CGFloat) -> Void = { _ in }
    ) {
        self.given = given
        self.committed = committed
        self.tentative = tentative
        self.isOver = isOver
        self.notice = notice
        self.lines = lines
        self.onTextHeight = onTextHeight
    }

    /// Rises a little into its place, and settles back down as it goes; Reduce Motion: fades only.
    public static func transition(reduceMotion: Bool) -> some Transition {
        PoseTransition(pose: reduceMotion ? Motion.Voice.faded : Motion.Voice.wordsBelow)
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            switch notice {
            case .empty(let text): message(text, Palette.secondaryText)
            case .failed(let text): message(text, Palette.failure)
            case .liveLost(let text):
                message(text, Palette.tertiaryText)
                words
            case nil: words
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(Spacing.medium)
    }

    private func message(_ text: String, _ color: Color) -> some View {
        Text(text).font(Typography.callout).foregroundStyle(color)
    }

    private var look: LiveWords.Look { .composer(width: textWidth) }
    private var shownHeight: CGFloat { min(textHeight, look.height(ofLines: lines)) }

    @ViewBuilder private var words: some View {
        if !committed.isEmpty || !tentative.isEmpty {
            // Its own measured height up to the cap, never the space it's offered (an overlay offers one line).
            ScrollView { text }
                .scrollPosition($position)
                .scrollIndicators(.never)
                .scrollDisabled(textHeight <= shownHeight)
                .defaultScrollAnchor(.bottom)
                // Following, new words keep the end in view; scrolled back, the words hold still.
                .defaultScrollAnchor(following ? .bottom : nil, for: .sizeChanges)
                .onScrollPhaseChange { old, new, context in
                    followNewest(after: old, new, context.geometry)
                }
                .scrollEdgeFade()
                .frame(height: shownHeight)
                .onChange(of: shownHeight, initial: true) { _, height in onTextHeight(height) }
        }
    }

    private var text: some View {
        LiveWords(
            committed: committed, tentative: tentative, look: look,
            settling: isOver ? Palette.primaryText : Palette.tertiaryText, given: given, isOver: isOver
        )
        .frame(minWidth: .zero, maxWidth: .infinity, alignment: .leading)
        .onGeometryChange(for: CGSize.self, of: \.size) {
            textWidth = $0.width
            textHeight = $0.height
        }
    }

    /// The reader scrolling the words: scrolled back, they hold still, then follow again.
    private func followNewest(after old: ScrollPhase, _ new: ScrollPhase, _ geometry: ScrollGeometry) {
        switch new {
        case .interacting:
            resuming?.cancel()
            following = false
        case .idle where old == .interacting || old == .decelerating:
            guard geometry.contentSize.height - geometry.visibleRect.maxY > Motion.Voice.slack else {
                following = true
                return
            }
            resuming = Task {
                try? await Task.sleep(for: .seconds(Motion.Voice.resume))
                guard !Task.isCancelled else { return }
                following = true
                withAnimation(Motion.Voice.animation(Motion.Voice.softIn, reduceMotion: reduceMotion)) {
                    position.scrollTo(edge: .bottom)
                }
            }
        default:
            break
        }
    }
}

#Preview("Spoken words") {
    VStack(spacing: Spacing.large) {
        SpokenWords(committed: "Remind me to send the Atlas numbers ", tentative: "to Priya", isOver: false)
        SpokenWords(
            committed: "", tentative: "", isOver: true, notice: .empty("Didn’t catch anything"))
    }
    .frame(width: Layout.chatColumn)
    .background(Palette.page)
    .motionStill(true)
}
