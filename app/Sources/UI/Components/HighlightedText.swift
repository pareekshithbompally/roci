import SwiftUI

/// Text with a search's matched words marked: strong (`Typography.matchWeight`) on a soft accent (`Palette.matchFill`),
/// in the caller's font.
public struct HighlightedText: View {
    private let text: String
    private let ranges: [Range<Int>]

    /// `ranges`: the matches as UTF-8 byte offsets into `text`; one out of bounds or splitting a character is ignored.
    public init(text: String, ranges: [Range<Int>]) {
        self.text = text
        self.ranges = ranges
    }

    public var body: some View {
        var cursor = text.startIndex
        var line = Text(verbatim: "")
        for match in Self.matches(in: text, ranges) where match.lowerBound >= cursor {
            let plain = Text(verbatim: String(text[cursor..<match.lowerBound]))
            var marked = AttributedString(text[match])
            marked.backgroundColor = Palette.matchFill
            let strong = Text(marked)
                .fontWeight(Typography.matchWeight)
                .foregroundStyle(Palette.matchText)
            line = Text("\(line)\(plain)\(strong)")
            cursor = match.upperBound
        }
        return Text("\(line)\(Text(verbatim: String(text[cursor...])))")
    }

    /// The ranges that land on character boundaries, in order; overlapping ones are skipped by the caller's cursor.
    static func matches(in text: String, _ ranges: [Range<Int>]) -> [Range<String.Index>] {
        ranges.compactMap { range in
            guard range.lowerBound >= 0, !range.isEmpty,
                let lower = index(range.lowerBound, in: text), let upper = index(range.upperBound, in: text)
            else { return nil }
            return lower..<upper
        }
        .sorted { $0.lowerBound < $1.lowerBound }
    }

    /// The character boundary at a UTF-8 offset, or nil when the offset is out of bounds or inside a character.
    private static func index(_ offset: Int, in text: String) -> String.Index? {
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
    }
    .padding(Spacing.large)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .background(Palette.page)
}
