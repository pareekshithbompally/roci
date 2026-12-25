import AppKit
import SwiftUI

/// A run of inline Markdown, parsed once when its block is made; drawing it only styles what was parsed.
public struct InlineMarkdown: Hashable, Sendable, ExpressibleByStringLiteral {
    /// A piece of the line: text as parsed, or a formula drawn in the line.
    enum Piece: Equatable, Sendable {
        case text(AttributedString)
        case math(String)
    }

    /// The Markdown as written.
    public let source: String
    /// Its words are still arriving: a mark not yet closed styles them to the end (`InlineParser`).
    let isOpen: Bool
    let pieces: [Piece]

    public init(_ source: String) {
        self.init(source, isOpen: false)
    }

    init(_ source: String, isOpen: Bool) {
        self.source = source
        self.isOpen = isOpen
        pieces = InlineParser.parse(source, isOpen: isOpen)
    }

    /// The same words, still arriving.
    var opened: InlineMarkdown { InlineMarkdown(source, isOpen: true) }

    public init(stringLiteral source: String) {
        self.init(source)
    }

    public static func == (lhs: InlineMarkdown, rhs: InlineMarkdown) -> Bool {
        lhs.source == rhs.source && lhs.isOpen == rhs.isOpen
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(source)
        hasher.combine(isOpen)
    }

    /// Whether it says a link.
    var hasLink: Bool {
        pieces.contains { piece in
            guard case .text(let text) = piece else { return false }
            return text.runs.contains { $0.link != nil }
        }
    }

    /// The words as they show, markup read (a formula as its LaTeX).
    var shown: String { words { String($0.characters) } }

    /// The words as Read Aloud says them: where its sentence is looked for.
    var spoken: String { words { String($0.spoken.map(\.character)) } }

    private func words(of text: (AttributedString) -> String) -> String {
        pieces.map { piece in
            switch piece {
            case .text(let run): text(run)
            case .math(let latex): latex
            }
        }.joined()
    }

    /// The line, its formulas for `dark`, with Read Aloud's highlight where it falls; nothing is parsed.
    @MainActor func text(dark: Bool, highlight: SpokenHighlight?) -> Text {
        pieces.reduce(Text(verbatim: "")) { line, piece in
            switch piece {
            case .text(let text):
                return Text("\(line)\(Self.styled(text, highlight: highlight))")
            case .math(let latex):
                return Text("\(line)\(Self.formula(latex, dark: dark))")
            }
        }
    }

    /// Parsed text in the kit's styles.
    @MainActor private static func styled(_ parsed: AttributedString, highlight: SpokenHighlight?)
        -> Text
    {
        var attributed = parsed
        for run in attributed.runs {
            if run.inlinePresentationIntent?.contains(.code) == true {
                attributed[run.range].font = Typography.inlineCode.font()
                attributed[run.range].backgroundColor = Palette.layer2
            }
            if run.link != nil { attributed[run.range].foregroundColor = Palette.accent }
        }
        highlight?.apply(to: &attributed)
        return attributed.runs.reduce(Text(verbatim: "")) { line, run in
            var piece = AttributedString(attributed[run.range])
            guard var intent = run.inlinePresentationIntent, intent.contains(.stronglyEmphasized) else {
                return Text("\(line)\(Text(marking: piece))")
            }
            intent.remove(.stronglyEmphasized)
            piece.inlinePresentationIntent = intent
            return Text("\(line)\(Text(marking: piece).fontWeight(Typography.strongWeight))")
        }
    }

    /// An inline formula as an image on the text's baseline; its LaTeX between `$` where it can't be drawn.
    @MainActor private static func formula(_ latex: String, dark: Bool) -> Text {
        let size = Typography.proseSize
        guard let image = MathRenderer.image(latex: latex, fontSize: size, inline: true, dark: dark) else {
            return Text(verbatim: "$\(latex)$")
        }
        let descent = MathRenderer.descent(latex: latex, fontSize: size, dark: dark)
        return Text(Image(nsImage: image)).baselineOffset(-descent)
    }
}
