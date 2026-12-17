import AppKit
import SwiftUI

/// A code block: the code in monospace, coloured by its language, which a slim header names when there is one.
struct CodeBlockView: View {
    let language: String?
    let code: String
    /// Still arriving: its newest characters fade in.
    var edge: MarkdownView.LiveEdge?
    @State private var isHovered = false
    /// The code as last coloured, and the colours.
    @State private var colored: (source: String, text: AttributedString)?

    init(language: String?, code: String, edge: MarkdownView.LiveEdge? = nil) {
        self.language = language
        self.code = code
        self.edge = edge
        _colored = State(initialValue: CodeHighlighter.cached(code, language: language).map { (code, $0) })
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let language {
                Text(language)
                    .font(Typography.label)
                    .foregroundStyle(Palette.tertiaryText)
                    .padding(.horizontal, Spacing.medium)
                    .frame(minHeight: Control.small)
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
                .opacity(isHovered ? 1 : 0)
        }
        .background(Palette.raised, in: .rect(cornerRadius: Radius.block))
        .clipShape(.rect(cornerRadius: Radius.block))
        .onHover { isHovered = $0 }
        .task(id: code) { await color() }
    }

    @ViewBuilder private var codeText: some View {
        if let edge { Text(shown).textRenderer(RevealFade(ages: edge.ages, rises: true)) } else { Text(shown) }
    }

    /// The coloured code, then whatever came after it plain; the code plain when none of it is coloured yet.
    private var shown: AttributedString {
        // A block just opened holds its first line's room, so it doesn't spring open when its words come.
        guard !code.isEmpty else { return AttributedString(" ") }
        guard let colored, code.hasPrefix(colored.source) else { return AttributedString(code) }
        return colored.text + AttributedString(String(code.dropFirst(colored.source.count)))
    }

    /// Colours the code; code that is still growing waits for a pause first.
    private func color() async {
        if colored?.source == code { return }
        if let colored, colored.source != code, code.hasPrefix(colored.source) {
            try? await Task.sleep(for: .seconds(Motion.recolorPause))
            guard !Task.isCancelled else { return }
        }
        guard let text = await CodeHighlighter.colored(code, language: language),
            !Task.isCancelled
        else { return }
        colored = (code, text)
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
