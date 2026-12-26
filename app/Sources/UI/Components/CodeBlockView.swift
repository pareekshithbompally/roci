import SwiftUI

/// A code block: the code in monospace, coloured by its language, which a slim header names when there is one.
struct CodeBlockView: View {
    let language: String?
    let code: String
    /// Still arriving: its newest characters fade in.
    var edge: MarkdownView.LiveEdge?
    @State private var isHovered = false
    @ScaledSize(limit: Layout.controlGrowth) private var bar = Control.small
    /// The code as last coloured, and the colours.
    @State private var colored: (source: String, text: AttributedString)?
    /// When the colours were last made, and whether a colouring is under way.
    @State private var coloredAt = Date.distantPast
    @State private var isColoring = false
    /// A streaming block in pieces, so only the newest piece draws again as its words arrive.
    @State private var pieces = CodePieces()

    init(language: String?, code: String, edge: MarkdownView.LiveEdge? = nil) {
        self.language = language
        self.code = code
        self.edge = edge
        _colored = State(initialValue: CodeHighlighter.cached(code, language: language).map { (code, $0) })
    }

    /// A bar over the code names its language; the iPhone's always stands, as Copy has its place in it.
    private var hasBar: Bool {
        #if os(macOS)
            language != nil
        #else
            true
        #endif
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if hasBar {
                Text(language ?? "")
                    .font(Typography.label)
                    .foregroundStyle(Palette.tertiaryText)
                    .padding(.horizontal, Spacing.medium)
                    .frame(minHeight: bar)
                Divider()
            }
            ScrollView(.horizontal) {
                codeText
                    .font(Typography.code)
                    .lineSpacing(Typography.codeLineSpacing)
                    .foregroundStyle(Palette.primaryText)
                    .padding(.horizontal, Spacing.medium)
                    .padding(.vertical, Spacing.small)
            }
            // A scroller that takes room would make the block taller mid-stream: none until the code is whole.
            .scrollIndicators(edge == nil ? .automatic : .never)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .topTrailing) {
            // On the block's own ground, so it reads over a long first line.
            CopyButton(code)
                .background(Palette.raised, in: .rect(cornerRadius: Radius.small))
                .padding(.trailing, Spacing.xSmall)
                .frame(minHeight: Control.small)
                .shownOnHover(isHovered)
        }
        .background(Palette.raised, in: .rect(cornerRadius: Radius.block))
        .clipShape(.rect(cornerRadius: Radius.block))
        .onHover { isHovered = $0 }
        .task(id: code) { await color() }
    }

    @ViewBuilder private var codeText: some View {
        if let edge {
            let cut = pieces.cut(code, colored: colored, shown: { shown })
            // Stacked with the code's own line spacing, so the joins read as one block.
            VStack(alignment: .leading, spacing: Typography.codeLineSpacing) {
                ForEach(Array(zip(cut.pieces, cut.shares(of: edge.ages)).enumerated()), id: \.offset) { _, part in
                    CodePiece(piece: part.0, ages: part.1).equatable()
                }
            }
        } else {
            Text(shown)
        }
    }

    /// The coloured code, then whatever came after it plain; the code plain when none of it is coloured yet.
    private var shown: AttributedString {
        // A block just opened holds its first line's room, so it doesn't spring open when its words come.
        guard !code.isEmpty else { return AttributedString(" ") }
        guard let colored, code.hasPrefix(colored.source) else { return AttributedString(code) }
        return colored.text + AttributedString(String(code.dropFirst(colored.source.count)))
    }

    /// Colours the code; code still growing is coloured at most once a beat, so a stream that never rests keeps up.
    private func color() async {
        if colored?.source == code { return }
        if let colored, code.hasPrefix(colored.source) {
            let wait = Motion.recolorPause - Date.now.timeIntervalSince(coloredAt)
            if wait > 0 { try? await Task.sleep(for: .seconds(wait)) }
            guard !Task.isCancelled else { return }
        }
        guard !isColoring else { return }
        isColoring = true
        defer { isColoring = false }
        // Kept even if more code came meanwhile: it colours what came before, and the rest shows plain.
        guard let text = await CodeHighlighter.colored(code, language: language),
            code.count > colored?.source.count ?? -1
        else { return }
        colored = (code, text)
        coloredAt = .now
    }
}

/// A streaming block cut every `lines` lines, made again only when its code or colours change.
private final class CodePieces {
    private static let lines = 40

    /// A piece's text, and a number that changes only when its text does, so an unchanged piece is never redrawn.
    struct Piece {
        let text: AttributedString
        /// Its characters, counted once.
        let count: Int
        let revision: Int
    }

    struct Cut {
        let pieces: [Piece]
        /// Characters after the last piece (a line break just arrived), which draw nothing.
        let after: Int

        /// Each piece's share of the newest characters' ages, newest first; the break between pieces takes one.
        func shares(of ages: [Double]) -> [[Double]] {
            var rest = ages.dropFirst(after)
            var shares: [[Double]] = []
            for piece in pieces.reversed() {
                shares.append(Array(rest.prefix(piece.count)))
                rest = rest.dropFirst(piece.count + 1)
            }
            return shares.reversed()
        }
    }

    private var code: String?
    private var source: String?
    private var last = Cut(pieces: [], after: 0)
    private var revisions = 0

    func cut(
        _ code: String, colored: (source: String, text: AttributedString)?, shown: () -> AttributedString
    ) -> Cut {
        guard code != self.code || colored?.source != source else { return last }
        self.code = code
        source = colored?.source
        let texts = Self.split(shown())
        let pieces = texts.enumerated().map { index, text in
            if index < last.pieces.count, last.pieces[index].text == text { return last.pieces[index] }
            revisions += 1
            return Piece(text: text, count: text.characters.count, revision: revisions)
        }
        let after = code.count - pieces.reduce(pieces.count - 1) { $0 + $1.count }
        last = Cut(pieces: pieces, after: max(after, 0))
        return last
    }

    /// The text in pieces of `lines` lines, the line breaks between them left out; a piece is never empty.
    private static func split(_ text: AttributedString) -> [AttributedString] {
        var pieces: [AttributedString] = []
        var start = text.startIndex
        var breaks = 0
        for index in text.characters.indices where text.characters[index] == "\n" {
            breaks += 1
            guard breaks.isMultiple(of: lines) else { continue }
            pieces.append(AttributedString(text[start..<index]))
            start = text.characters.index(after: index)
        }
        if start < text.endIndex || pieces.isEmpty { pieces.append(AttributedString(text[start...])) }
        return pieces
    }
}

/// One piece of a streaming block: drawn again only while its own newest characters fade in.
private struct CodePiece: View, Equatable {
    let piece: CodePieces.Piece
    let ages: [Double]

    nonisolated static func == (lhs: CodePiece, rhs: CodePiece) -> Bool {
        lhs.piece.revision == rhs.piece.revision && lhs.ages == rhs.ages
    }

    var body: some View {
        if ages.isEmpty {
            Text(piece.text)
        } else {
            Text(piece.text).textRenderer(RevealFade(ages: ages, rises: true))
        }
    }
}

#Preview("Code block, no language") {
    CodeBlockView(language: nil, code: "one line\nanother")
        .frame(width: Layout.chatColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}

#Preview("Code block") {
    CodeBlockView(language: "swift", code: "let answer = 42\nprint(answer)")
        .frame(width: Layout.chatColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}

#Preview("Code block coloured", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewTall)) {
    let code = """
        // Greets each name, skipping empty ones.
        struct Greeter {
            let prefix: String = "Hello"
            func greet(_ names: [String]) -> Int {
                var count = 0
                for name in names where !name.isEmpty {
                    print("\\(prefix), \\(name)!")
                    count += 1
                }
                return count
            }
        }
        """
    VStack(spacing: Spacing.large) {
        CodeBlockView(language: "swift", code: code).environment(\.colorScheme, .light)
            .padding(Spacing.large).background(Palette.page).environment(\.colorScheme, .light)
        CodeBlockView(language: "swift", code: code).environment(\.colorScheme, .dark)
            .padding(Spacing.large).background(Palette.page).environment(\.colorScheme, .dark)
    }
}
