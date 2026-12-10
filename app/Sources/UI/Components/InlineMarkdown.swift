import AppKit
import SwiftUI

/// A run of inline Markdown (bold, italic, code, links, inline formulas), parsed once when its block is made; drawing it
/// only styles what was parsed. Equal by its source.
public struct InlineMarkdown: Hashable, Sendable, ExpressibleByStringLiteral {
    /// A piece of the line: text as parsed, or a formula drawn in the line.
    enum Piece: Sendable {
        case text(AttributedString)
        case math(String)
    }

    /// The Markdown as written.
    public let source: String
    let pieces: [Piece]

    public init(_ source: String) {
        self.source = source
        pieces = InlineMath.split(source).map { piece in
            switch piece {
            case .text(let text): .text(Self.parse(text))
            case .math(let latex): .math(latex)
            }
        }
    }

    public init(stringLiteral source: String) {
        self.init(source)
    }

    public static func == (lhs: InlineMarkdown, rhs: InlineMarkdown) -> Bool {
        lhs.source == rhs.source
    }

    public func hash(into hasher: inout Hasher) {
        hasher.combine(source)
    }

    /// The words as they show, markup read (a formula as its LaTeX): where Read Aloud's sentence is looked for.
    var shown: String {
        pieces.map { piece in
            switch piece {
            case .text(let text): String(text.characters)
            case .math(let latex): latex
            }
        }.joined()
    }

    /// The line drawn at `scale`, its formulas for `dark`, with Read Aloud's highlight where it falls; nothing is parsed.
    @MainActor func text(dark: Bool, scale: CGFloat, highlight: SpokenHighlight?) -> Text {
        pieces.reduce(Text(verbatim: "")) { line, piece in
            switch piece {
            case .text(let text):
                return Text("\(line)\(Self.styled(text, scale: scale, highlight: highlight))")
            case .math(let latex):
                return Text("\(line)\(Self.formula(latex, dark: dark, scale: scale))")
            }
        }
    }

    /// Inline Markdown as attributed text; plain where it doesn't parse.
    private static func parse(_ text: String) -> AttributedString {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        return (try? AttributedString(markdown: text, options: options)) ?? AttributedString(text)
    }

    /// Parsed text in the kit's styles at `scale`: code in its face on its ground, links in the accent, strong runs at
    /// the prose's strong weight, and the highlight.
    @MainActor private static func styled(_ parsed: AttributedString, scale: CGFloat, highlight: SpokenHighlight?)
        -> Text
    {
        var attributed = parsed
        for run in attributed.runs {
            if run.inlinePresentationIntent?.contains(.code) == true {
                attributed[run.range].font = Typography.inlineCode.font(scale: scale)
                attributed[run.range].backgroundColor = Palette.layer2
            }
            if run.link != nil { attributed[run.range].foregroundColor = Palette.copper }
        }
        highlight?.apply(to: &attributed)
        return attributed.runs.reduce(Text(verbatim: "")) { line, run in
            var piece = AttributedString(attributed[run.range])
            guard var intent = run.inlinePresentationIntent, intent.contains(.stronglyEmphasized) else {
                return Text("\(line)\(Text(piece))")
            }
            intent.remove(.stronglyEmphasized)
            piece.inlinePresentationIntent = intent
            return Text("\(line)\(Text(piece).fontWeight(Typography.strongWeight))")
        }
    }

    /// An inline formula as an image on the text's baseline; its LaTeX between `$` where it can't be drawn.
    @MainActor private static func formula(_ latex: String, dark: Bool, scale: CGFloat) -> Text {
        let size = Typography.proseSize * scale
        guard let image = MathRenderer.image(latex: latex, fontSize: size, inline: true, dark: dark) else {
            return Text(verbatim: "$\(latex)$")
        }
        let descent = MathRenderer.descent(latex: latex, fontSize: size, dark: dark)
        return Text(Image(nsImage: image)).baselineOffset(-descent)
    }
}
