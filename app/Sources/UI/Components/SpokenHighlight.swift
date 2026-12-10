import SwiftUI

/// What Read Aloud is saying now, as macOS Spoken Content draws it: the sentence on the soft accent, its word underlined.
public struct SpokenHighlight: Hashable, Sendable {
    public var sentence: String
    /// The spoken word's characters within `sentence` (Rust's offset), when the voice times words.
    public var word: Range<Int>?

    public init(sentence: String, word: Range<Int>? = nil) {
        self.sentence = sentence
        self.word = word
    }

    /// `text` with the sentence lit and its word underlined where the sentence is found; untouched where it isn't.
    func apply(to text: inout AttributedString) {
        let plain = String(text.characters)
        guard let found = plain.range(of: sentence) else { return }
        let start = plain.distance(from: plain.startIndex, to: found.lowerBound)
        text[characters(start..<start + sentence.count, of: text)].backgroundColor = Palette.matchFill
        guard let word, word.upperBound <= sentence.count else { return }
        text[characters(start + word.lowerBound..<start + word.upperBound, of: text)].underlineStyle =
            Text.LineStyle(pattern: .solid, color: Palette.copper)
    }

    private func characters(_ range: Range<Int>, of text: AttributedString) -> Range<AttributedString.Index> {
        let lower = text.index(text.startIndex, offsetByCharacters: range.lowerBound)
        return lower..<text.index(lower, offsetByCharacters: range.count)
    }
}

extension MarkdownBlock {
    /// Whether the block's words hold `sentence` (inline markup read as it shows), so only that block is lit.
    func holds(_ sentence: String) -> Bool {
        let shown = { (text: String) in
            let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
            return (try? AttributedString(markdown: text, options: options)).map { String($0.characters) } ?? text
        }
        switch self {
        case .heading(_, let text), .paragraph(let text), .quote(let text): return shown(text).contains(sentence)
        case .bulletList(let items), .numberedList(_, let items): return items.contains { shown($0).contains(sentence) }
        case .code, .math, .table, .rule: return false
        }
    }
}

/// Plain text with Read Aloud's highlight (a saved reply's words in Gallery).
public struct SpokenText: View {
    private let text: String
    private let highlight: SpokenHighlight?

    public init(_ text: String, highlight: SpokenHighlight?) {
        self.text = text
        self.highlight = highlight
    }

    public var body: some View {
        var attributed = AttributedString(text)
        highlight?.apply(to: &attributed)
        return Text(attributed)
    }
}

#Preview("Spoken highlight") {
    SpokenText(
        "The review moved to Friday. Priya owns the budget numbers and will share them by Thursday noon.",
        highlight: SpokenHighlight(
            sentence: "Priya owns the budget numbers and will share them by Thursday noon.", word: 15..<21)
    )
    .padding(Spacing.large)
    .frame(width: Layout.chatColumn)
    .background(Palette.page)
}
