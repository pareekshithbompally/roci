import SwiftUI

/// A recording and its words, the same wherever one is played: the player, and under it the words, which light as they
/// are said, scroll along, and play from the one pressed.
public struct RecordingPlayer: View {
    /// Where it stands: a reply's card, an item's details popover, or a sheet it has to itself.
    public enum Place: Sendable {
        case reply, details, sheet

        /// The words scroll past this height; nil takes the room there is.
        fileprivate var wordsHeight: CGFloat? {
            switch self {
            case .reply: Layout.recordingWordsHeight
            case .details: Layout.detailsTextMaxHeight
            case .sheet: nil
            }
        }
    }

    private let playback: AudioPlayback
    private let track: SpokenTrack?
    private let place: Place

    /// `track`: nil until its words are read, or when it has none.
    public init(_ playback: AudioPlayback, track: SpokenTrack?, in place: Place) {
        self.playback = playback
        self.track = track
        self.place = place
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            AudioPlayerControls(playback, skips: place == .details)
            if let track {
                RecordingWords(track: track, playback: playback, maxHeight: place.wordsHeight, unfolds: place == .reply)
            }
        }
    }
}

/// The words, following the player until the reader scrolls them, and again once they play from somewhere else.
private struct RecordingWords: View {
    let track: SpokenTrack
    let playback: AudioPlayback
    let maxHeight: CGFloat?
    /// All of the text can be shown in place.
    let unfolds: Bool
    @State private var position = ScrollPosition()
    @State private var isFollowing = true
    @State private var isUnfolded = false
    @State private var textHeight: CGFloat = 0
    @State private var shownHeight: CGFloat = 0
    /// How far the words are scrolled.
    @State private var offset: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.compact) {
            ScrollView { words }
                .scrollPosition($position)
                .scrollIndicators(.never)
                .scrollDisabled(textHeight <= shownHeight)
                .onScrollPhaseChange { _, phase in
                    if phase == .interacting { isFollowing = false }
                }
                .onScrollSettled { offset = $0.contentOffset.y + $0.contentInsets.top }
                .scrollEdgeFade()
                .frame(maxHeight: isUnfolded ? nil : maxHeight)
                .fixedSize(horizontal: false, vertical: maxHeight != nil)
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { shownHeight = $0 }
            if unfolds, let maxHeight, textHeight > maxHeight { FoldToggle(isExpanded: $isUnfolded) }
        }
        .motion(Motion.standard, value: isUnfolded)
        .onChange(of: playback.isPlaying) { _, isPlaying in
            if isPlaying { isFollowing = true }
        }
    }

    private var words: some View {
        let heard = playback.isUnderWay ? track.heard(at: playback.position) : nil
        return HighlightedText(text: track.text, current: heard?.sentence, word: heard?.word)
            .font(Typography.body)
            .foregroundStyle(Palette.primaryText)
            .overlayPreferenceValue(Text.LayoutKey.self) { laid in
                GeometryReader { proxy in
                    if track.isTimed, let laid = laid.first {
                        places(LaidWords(text: track.text, layout: laid.layout, origin: proxy[laid.origin]), of: heard)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { textHeight = $0 }
    }

    /// Over the words: a press plays from the one under it, and the line being said is kept in view.
    private func places(_ laid: LaidWords, of heard: SpokenTrack.Heard?) -> some View {
        Color.clear
            .contentShape(.rect)
            .onTapGesture(coordinateSpace: .local) { point in
                guard playback.duration > 0, let start = laid.byte(at: point).flatMap(track.start(at:)) else { return }
                isFollowing = true
                playback.play(from: start)
            }
            .onChange(of: heard.flatMap { laid.line(of: ($0.word ?? $0.sentence).lowerBound) }, initial: true) {
                keepInView($1)
            }
    }

    /// Scrolls so the line before `line` leads; with nothing being said, back to the start.
    private func keepInView(_ line: CGRect?) {
        guard isFollowing, textHeight > shownHeight else { return }
        let top = line.map { min(max($0.minY - $0.height, 0), textHeight - shownHeight) } ?? 0
        // Already there: a scroll with nowhere to go could move the chat around it instead.
        guard top.rounded() != offset.rounded() else { return }
        withAnimation(Motion.animation(Motion.standard, reduceMotion: reduceMotion)) { position.scrollTo(y: top) }
    }
}

/// Where a text's words stand as laid out, from a byte of it to its line and back.
private struct LaidWords {
    let text: String
    let layout: Text.Layout
    let origin: CGPoint

    /// The line the word at `byte` is on.
    func line(of byte: Int) -> CGRect? {
        guard let first = layout.first.flatMap(Self.start) else { return nil }
        let unit = text.utf16.distance(from: text.startIndex, to: text.utf8.index(text.startIndex, offsetBy: byte))
        let line = layout.last { line in Self.start(of: line).map { first.distance(to: $0) <= unit } ?? false }
        return line?.typographicBounds.rect.offsetBy(dx: origin.x, dy: origin.y)
    }

    /// The byte of the text drawn at `point`; nil beside the words.
    func byte(at point: CGPoint) -> Int? {
        let spot = CGPoint(x: point.x - origin.x, y: point.y - origin.y)
        guard let first = layout.first.flatMap(Self.start),
            let line = layout.first(where: { $0.typographicBounds.rect.contains(spot) }),
            let run = line.first(where: { $0.typographicBounds.rect.contains(spot) }),
            let glyph = run.first(where: { $0.typographicBounds.rect.contains(spot) }),
            let character = glyph.characterIndices.first,
            let index = text.utf16.index(
                text.startIndex, offsetBy: first.distance(to: character), limitedBy: text.endIndex)
        else { return nil }
        return text.utf8.distance(from: text.startIndex, to: index)
    }

    /// A line's first character.
    private static func start(of line: Text.Layout.Line) -> Text.Layout.CharacterIndex? {
        line.compactMap { $0.characterIndices.min() }.min()
    }
}

#Preview("Recording player", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    let track = SpokenTrack(
        String(repeating: "The review moved to Friday. Priya will share the budget by noon. ", count: 6))
    VStack(alignment: .leading, spacing: Spacing.large) {
        ContentCard { RecordingPlayer(AudioPlayback(), track: track, in: .reply) }
        ContentCard { RecordingPlayer(AudioPlayback(), track: nil, in: .reply) }
    }
    .frame(maxWidth: Layout.recordingCardWidth)
    .padding(Spacing.large)
    .background(Palette.page)
}
