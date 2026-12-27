import SwiftUI

/// Text with a search's matched words marked (strong on a soft accent), in the caller's font; given the stretch in hand,
/// it is heard (`markHeard`) and the rest steps back to secondary text.
public struct HighlightedText: View {
    private let text: String
    private let ranges: [Range<Int>]
    private let current: Range<Int>?
    private let word: Range<Int>?
    private let style: TextStyle?
    private let color: Color
    @Environment(\.textAction) private var action

    /// `ranges`: the matches, `current`: the stretch in hand (a transcript's line being heard), and `word`: its word being
    /// said, as UTF-8 byte offsets into `text`; one out of bounds or splitting a character is ignored. Given its `style`
    /// and `color`, not the caller's font, its words take a page's `textAction`, and no word is underlined.
    public init(
        text: String, ranges: [Range<Int>] = [], current: Range<Int>? = nil, word: Range<Int>? = nil,
        style: TextStyle? = nil, color: Color = Palette.primaryText
    ) {
        self.text = text
        self.ranges = ranges
        self.current = current
        self.word = word
        self.style = style
        self.color = color
    }

    public var body: some View {
        #if os(macOS)
            if let style, let action { proseText(style, action: action) } else { styled }
        #else
            styled
        #endif
    }

    #if os(macOS)
        private func proseText(_ style: TextStyle, action: TextAction) -> some View {
            let heard = current.flatMap { Self.matches(in: text, [$0]).first }.map { NSRange($0, in: text) }
            let matches = Self.matches(in: text, ranges).map { NSRange($0, in: text) }
            return ProseText(
                words: ProseWords.plain(text, style: style, color: color, matches: matches, heard: heard),
                heard: heard, action: action)
        }
    #endif

    @ViewBuilder private var styled: some View {
        if let style { drawn.font(style).foregroundStyle(color) } else { drawn }
    }

    @ViewBuilder private var drawn: some View {
        if current == nil { marked } else { marked.textRenderer(HeardWash()) }
    }

    private var marked: Text {
        let matches = Self.matches(in: text, ranges)
        let current = current.flatMap { Self.matches(in: text, [$0]).first }
        // Cut where any mark starts or ends; each piece is wholly in or out of each.
        let word = word.flatMap { Self.matches(in: text, [$0]).first }
        let marks = matches + [current, word].compactMap(\.self)
        let cuts = Set(marks.flatMap { [$0.lowerBound, $0.upperBound] } + [text.startIndex, text.endIndex]).sorted()
        return zip(cuts, cuts.dropFirst()).reduce(Text(verbatim: "")) { line, cut in
            let words = piece(
                cut.0..<cut.1, isMatch: matches.contains { $0.contains(cut.0) },
                inHand: current.map { $0.contains(cut.0) }, isSaid: word?.contains(cut.0) == true)
            return Text("\(line)\(words)")
        }
    }

    /// A piece of the text: a match strong on the soft accent; else, given a stretch in hand, heard in it (`inHand`),
    /// its word being said underlined, or in secondary text outside it; else plain.
    private func piece(_ range: Range<String.Index>, isMatch: Bool, inHand: Bool?, isSaid: Bool) -> Text {
        var words = AttributedString(text[range])
        guard isMatch else {
            switch inHand {
            case true?:
                words.markHeard(words.startIndex..<words.endIndex)
                if isSaid { words.markSaid(words.startIndex..<words.endIndex) }
                return Text(marking: words)
            case false?: words.foregroundColor = Palette.secondaryText
            case nil: break
            }
            return Text(words)
        }
        words.backgroundColor = Palette.matchFill
        return Text(words).fontWeight(Typography.matchWeight).foregroundStyle(Palette.matchText)
    }

    /// The ranges that land on character boundaries, in order.
    nonisolated static func matches(in text: String, _ ranges: [Range<Int>]) -> [Range<String.Index>] {
        ranges.compactMap { range in
            guard range.lowerBound >= 0, !range.isEmpty,
                let lower = index(range.lowerBound, in: text), let upper = index(range.upperBound, in: text)
            else { return nil }
            return lower..<upper
        }
        .sorted { $0.lowerBound < $1.lowerBound }
    }

    /// The character boundary at a UTF-8 offset, or nil when the offset is out of bounds or inside a character.
    private nonisolated static func index(_ offset: Int, in text: String) -> String.Index? {
        guard let utf8 = text.utf8.index(text.utf8.startIndex, offsetBy: offset, limitedBy: text.utf8.endIndex) else {
            return nil
        }
        return String.Index(utf8, within: text)
    }
}

#Preview("Highlighted text", traits: .fixedLayout(width: Layout.paletteWidth, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.medium) {
        HighlightedText(text: "Launch review with the meter team", ranges: [0..<6, 23..<28])
            .font(Typography.body)
            .foregroundStyle(Palette.primaryText)
        HighlightedText(
            text: "…ask whether the meter shipment can move to Thursday, "
                + "and if not, what it would take to keep the date…",
            ranges: [19..<24, 25..<33]
        )
        .font(Typography.callout)
        .foregroundStyle(Palette.secondaryText)
        .lineLimit(2)
        // "Café" 0..<5, "naïve" 9..<15, "日本語" 26..<35; 12..<13 splits "ï" and is ignored.
        HighlightedText(text: "Café et naïve idée — 日本語のメモ", ranges: [0..<5, 9..<15, 12..<13, 26..<35])
            .font(Typography.body)
            .foregroundStyle(Palette.secondaryText)
        HighlightedText(text: "Out of bounds is ignored", ranges: [0..<3, 20..<99])
            .font(Typography.body)
            .foregroundStyle(Palette.secondaryText)
        // The playing line "It shipped Friday." 20..<38, a match inside it.
        HighlightedText(text: "First, the release. It shipped Friday. Docs next.", ranges: [31..<37], current: 20..<38)
            .font(Typography.prose)
            .foregroundStyle(Palette.primaryText)
    }
    .padding(Spacing.large)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .background(Palette.page)
}
