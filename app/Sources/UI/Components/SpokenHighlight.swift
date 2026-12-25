import SwiftUI

/// What Read Aloud is saying now, as macOS Spoken Content draws it: the sentence heard (`markHeard`), its word underlined.
public struct SpokenHighlight: Hashable, Sendable {
    public var sentence: String
    /// The spoken word's characters within `sentence` (Rust's offset), when the voice times words.
    public var word: Range<Int>?

    public init(sentence: String, word: Range<Int>? = nil) {
        self.sentence = sentence
        self.word = word
    }

    /// `text` with the sentence heard and its word underlined where the sentence is found; untouched where it isn't.
    func apply(to text: inout AttributedString) {
        let spoken = text.spoken
        let plain = String(spoken.map(\.character))
        guard let found = plain.range(of: sentence) else { return }
        let start = plain.distance(from: plain.startIndex, to: found.lowerBound)
        let places = spoken.map(\.at)
        guard let heard = Self.stretch(start..<start + sentence.count, of: places, in: text) else { return }
        text.markHeard(heard)
        guard let word, word.upperBound <= sentence.count,
            let said = Self.stretch(start + word.lowerBound..<start + word.upperBound, of: places, in: text)
        else { return }
        text[said].underlineStyle = Text.LineStyle(pattern: .solid, color: Palette.accent)
    }

    /// The stretch of `text` from the first to the last of the characters `range` picks from `places`.
    private static func stretch(
        _ range: Range<Int>, of places: [AttributedString.Index], in text: AttributedString
    ) -> Range<AttributedString.Index>? {
        guard !range.isEmpty, range.upperBound <= places.count else { return nil }
        return places[range.lowerBound]..<text.characters.index(after: places[range.upperBound - 1])
    }
}

extension MarkdownBlock {
    /// Whether the block's words hold `sentence` (as they show, parsed once with the block), so only that block is lit.
    func holds(_ sentence: String) -> Bool {
        switch self {
        case .heading(_, let text), .paragraph(let text), .quote(let text): text.spoken.contains(sentence)
        case .bulletList(let items), .numberedList(_, let items): items.contains { $0.spoken.contains(sentence) }
        case .code, .math, .table, .rule: false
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
        return attributed.runs.reduce(Text(verbatim: "")) { line, run in
            Text("\(line)\(Text(marking: AttributedString(attributed[run.range])))")
        }
        .textRenderer(HeardWash())
    }
}

/// Words being heard (Read Aloud's sentence, a playing transcript's line), set on text and drawn by `HeardWash`.
enum HeardKey: AttributedStringKey {
    typealias Value = Bool
    static let name = "Roci.heard"
}

extension AttributedString {
    /// Marks `range` as being heard: the accent, on the wash `HeardWash` draws.
    mutating func markHeard(_ range: Range<AttributedString.Index>) {
        self[range][HeardKey.self] = true
        self[range].foregroundColor = Palette.heardText
    }
}

extension Text {
    /// `piece` as text, tagged for `HeardWash` when it is being heard (a run of text marked whole or not at all).
    init(marking piece: AttributedString) {
        let text = Text(piece)
        self = piece.runs.contains { $0[HeardKey.self] == true } ? text.customAttribute(Heard()) : text
    }
}

/// The tag `HeardWash` finds on a run.
private struct Heard: TextAttribute {}

/// The wash under words being heard: one rounded fill per line, drawn before any text so none is covered.
struct HeardWash: TextRenderer {
    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout {
            let runs = line.filter { $0[Heard.self] != nil }.map(\.typographicBounds.rect)
            guard let first = runs.first else { continue }
            let wash = runs.dropFirst().reduce(first) { $0.union($1) }.insetBy(dx: -Spacing.hairline, dy: .zero)
            context.fill(Path(roundedRect: wash, cornerRadius: Radius.small), with: .color(Palette.heardFill))
        }
        for line in layout { context.draw(line) }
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
