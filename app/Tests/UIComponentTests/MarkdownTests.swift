import SwiftUI
import Testing

@testable import UI

@Suite struct MarkdownTests {
    @Test func blocksParse() {
        let blocks = MarkdownBlock.parse(
            """
            # Title
            Some **bold** text.

            - one
            - two

            1. first
            2. second

            | a | b |
            |---|---|
            | 1 | 2 |

            ```swift
            let x = 1
            ```
            """)
        #expect(
            blocks == [
                .heading(level: 1, text: "Title"), .paragraph("Some **bold** text."), .bulletList(["one", "two"]),
                .numberedList(start: 1, items: ["first", "second"]), .table(header: ["a", "b"], rows: [["1", "2"]]),
                .code(language: "swift", code: "let x = 1"),
            ])
    }

    /// Markdown parsed as it grows, one character at a time, ends as the same blocks as parsing it whole.
    @Test func growingMarkdownParsesAsAWhole() {
        let markdown = """
            # Title
            Some **bold** text.

            - one
            - two

            ```swift
            let x = 1

            let y = 2
            ```

            $$
            x^2
            $$

            | a | b |
            |---|---|
            | 1 | 2 |
            """
        var document = MarkdownDocument()
        var text = ""
        for character in markdown {
            text.append(character)
            document.update(text)
        }
        #expect(document.blocks == MarkdownBlock.parse(markdown))
    }

    /// Code with a language comes back coloured in the Palette's syntax roles; with none, it shows plain.
    @Test func codeIsColouredByItsLanguageAndPlainWithoutOne() async {
        let colored = await CodeHighlighter.colored("let answer = 42 // the answer", language: "swift")
        #expect((colored?.runs.count ?? 0) > 1)
        #expect(colored.map { String($0.characters) } == "let answer = 42 // the answer")
        #expect(await CodeHighlighter.colored("x", language: nil) == nil)
    }

    /// A block still arriving waits while it is only a marker; nothing is ever added to the text.
    @Test func unfinishedBlocksWait() {
        let cases = [
            ("Done.\n**Next", "Done.\n**Next"), ("```\nlet a = **b", "```\nlet a = **b"),
            ("Intro\n\n1. ", "Intro\n\n"), ("1. One\n2. ", "1. One\n"), ("1. One\n2", "1. One\n"),
            ("Next\n- ", "Next\n"), ("Next\n## ", "Next\n"), ("Code:\n```sw", "Code:\n"), ("Code:\n``", "Code:\n"),
            ("Next\n--", "Next\n"), ("Next\n***", "Next\n"), ("Next\n- [ ]", "Next\n"),
            ("So:\n$$\n\\frac{a}{", "So:\n"), ("$$x$$\nthen", "$$x$$\nthen"),
        ]
        for (streamed, shown) in cases {
            #expect(MarkdownDocument.arriving(streamed) == shown, "\(streamed)")
        }
    }

    /// A line's pieces with their styles named: c code, s strike, b bold, i italic, a link, m formula.
    private func written(_ source: String, isOpen: Bool = false) -> String {
        InlineMarkdown(source, isOpen: isOpen).pieces.map { piece in
            switch piece {
            case .math(let latex): "<m>\(latex)</m>"
            case .text(let text): text.runs.map { tagged(String(text[$0.range].characters), run: $0) }.joined()
            }
        }.joined()
    }

    private func tagged(_ words: String, run: AttributedString.Runs.Run) -> String {
        let intent = run.inlinePresentationIntent ?? []
        let styles: [(InlinePresentationIntent, String)] = [
            (.code, "c"), (.strikethrough, "s"), (.emphasized, "i"), (.stronglyEmphasized, "b"),
        ]
        let styled = styles.filter { intent.contains($0.0) }.reduce(words) { "<\($1.1)>\($0)</\($1.1)>" }
        return run.link == nil ? styled : "<a>\(styled)</a>"
    }

    @Test func inlineMarkdownReadsFormulasCodeLinksAndEmphasisTogether() {
        let cases = [
            ("**Area $x^2$ here**", "<b>Area </b><m>x^2</m><b> here</b>"), ("`a $b$ c`", "<c>a $b$ c</c>"),
            ("$x_{i}$ and $a^*$", "<m>x_{i}</m> and <m>a^*</m>"), ("Use \\(x+1\\) now", "Use <m>x+1</m> now"),
            ("$5 and $10 *x*", "$5 and $10 <i>x</i>"), ("$ not math $", "$ not math $"),
            ("**a*b*c**", "<b>a</b><b><i>b</i></b><b>c</b>"), ("***both***", "<b><i>both</i></b>"),
            ("**中文：**文字", "<b>中文：</b>文字"), ("**“quoted”**text", "<b>“quoted”</b>text"),
            ("snake_case_x", "snake_case_x"), ("handle_, do_, _it_", "handle_, do_, <i>it</i>"),
            ("2 * 3 * 4", "2 * 3 * 4"), ("**open", "**open"),
            ("a ~~b~~ c", "a <s>b</s> c"), ("~5 to ~10", "~5 to ~10"), ("`` a`b ``", "<c>a`b</c>"),
            ("`a\nb`", "<c>a b</c>"),
            ("[**b**](http://x)", "<a><b>b</b></a>"), ("[a](http://x/b_(c)_d)", "<a>a</a>"),
            ("[d](https://e.com \"T\")", "<a>d</a>"), ("![alt](http://x/y.png)", "alt"),
            ("[https://e.com](https://e.com)", "<a>https://e.com</a>"),
            ("**https://e.com**", "<a><b>https://e.com</b></a>"),
            ("https://e.com/_foo_bar now", "<a>https://e.com/_foo_bar</a> now"), ("me@e.com", "<a>me@e.com</a>"),
            ("<https://e.com>", "<a>https://e.com</a>"), ("one<br>two", "one<br>two"),
            ("cite [1] and [2, 3]", "cite [1] and [2, 3]"), ("[note](not an address)", "[note](not an address)"),
            ("\\*no\\*", "*no*"), ("a &amp; b", "a & b"), ("AT&T", "AT&T"),
            ("[app](file:///Applications/X.app)", "app"), ("react@18.2.0", "react@18.2.0"),
            ("请看https://e.com，谢谢", "请看<a>https://e.com</a>，谢谢"), ("$20–$30", "$20–$30"),
        ]
        for (source, drawn) in cases { #expect(written(source) == drawn, "\(source)") }
    }

    /// Words once shown never change: what shows at every moment is the start of what shows at the end.
    @Test func arrivingTextOnlyEverGrows() {
        let replies = [
            "Say **bold and *nested* words** then `let x = 1` done",
            "See [the docs](https://e.com/a_b) and cite [1] now. Great!",
            "The sum $x_{i}$ and \\(a^*\\) differ, at $5 and $10", "Set $HOME first, then snake_case and 2 * 3",
            "**Area $x^2$ here** and ~~gone~~ at https://e.com/_foo now", "``a `tick` in`` and ***both*** \\*no\\*",
            "An ![img](http://x/y.png) and AT&T &amp; co", "Open <https://e.com> or **[the *site*](https://e.com)**",
            "Set $HOME first, then edit {name} in the config", "cite [1](https://e.com) or [2, 3], [x] too",
            "请注意**关键点**是，参见[文档](https://e.com)", "It costs $20–$30 today",
        ]
        for reply in replies {
            let whole = InlineMarkdown(reply).shown
            for end in reply.indices {
                let shown = InlineMarkdown(String(reply[..<end]), isOpen: true).shown
                #expect(whole.hasPrefix(shown), "\(reply[..<end]) shows \(shown)")
            }
        }
    }

    @Test func openMarksStyleToTheEnd() {
        let cases = [
            ("**What", "<b>What</b>"), ("**bold*", "<b>bold</b>"), ("Say **", "Say "),
            ("**a and *b", "<b>a and </b><b><i>b</i></b>"), ("Run `swift te", "Run <c>swift te</c>"),
            ("**see [docs](https://e", "<b>see docs</b>"), ("2*3", "2*3"),
        ]
        for (source, drawn) in cases { #expect(written(source, isOpen: true) == drawn, "\(source)") }
    }

    /// A reply stopped inside a mark is drawn again with the mark as written, though its source is the same.
    @Test func aStoppedReplyShowsItsTextAsWritten() {
        var document = MarkdownDocument()
        document.update("**Half", streaming: true)
        let open = document.blocks
        document.update("**Half")
        #expect(document.blocks != open)
        #expect(document.blocks == [.paragraph("**Half")])
        #expect(document.shownCount == 6)
    }

    /// A long line of marks that never close is read without searching the rest of it again for each.
    @Test(.timeLimit(.minutes(1))) func aLongLineOfUnclosedMarksIsReadQuickly() {
        let line = String(repeating: "*a [b $c ~~d _e ", count: 5_000)
        #expect(InlineMarkdown(line).shown == line)
        #expect(!InlineMarkdown(line, isOpen: true).shown.isEmpty)
    }

    @Test func displayMathParses() {
        #expect(MarkdownBlock.parse("$$E = mc^2$$") == [.math("E = mc^2")])
        #expect(
            MarkdownBlock.parse("$$x$$ where x is one\n\nEnd") == [
                .math("x"), .paragraph("where x is one"), .paragraph("End"),
            ])
        #expect(MarkdownBlock.parse("\\[\n\\frac{a}{b}\n\\]") == [.math("\\frac{a}{b}")])
        #expect(MarkdownBlock.parse("```math\nx^2\n```") == [.math("x^2")])
    }

    /// A block's inline Markdown is parsed once, when the block is made: drawing it only styles what was parsed.
    @Test func inlineMarkdownIsParsedWithItsBlock() {
        guard case .paragraph(let text) = MarkdownBlock.parse("Some **bold** and `code`.").first else {
            Issue.record("not a paragraph")
            return
        }
        #expect(text.shown == "Some bold and code.")
        #expect(text == "Some **bold** and `code`.")
    }

    /// Read Aloud lights only the block that holds its sentence, and underlines the word at the offset Rust gave.
    @Test func theSpokenSentenceLightsItsBlockAndUnderlinesItsWord() {
        let sentence = "Priya owns the budget."
        var text = AttributedString("The review moved. \(sentence)")
        SpokenHighlight(sentence: sentence, word: 15..<21).apply(to: &text)
        let marked = { (isMarked: (AttributedString.Runs.Run) -> Bool) in
            text.runs.filter(isMarked).map { String(text[$0.range].characters) }.joined()
        }
        #expect(marked { $0[HeardKey.self] == true } == sentence)
        #expect(marked { $0.underlineStyle != nil } == "budget")
        #expect(MarkdownBlock.parse("# Plan\n\(sentence)").map { $0.holds(sentence) } == [false, true])
    }

    @Test func mermaidStaysCode() {
        #expect(
            MarkdownBlock.parse("```mermaid\ngraph TD; A-->B\n```") == [
                .code(language: "mermaid", code: "graph TD; A-->B")
            ])
    }

    /// Models pad their markers ("*   text"): the words start where the item's text does.
    @Test func listItemsAndLinesDropTheirLeadingSpaces() {
        #expect(MarkdownBlock.parse("*   One\n-  Two") == [.bulletList(["One", "Two"])])
        #expect(MarkdownBlock.parse("1.  One") == [.numberedList(start: 1, items: ["One"])])
        #expect(MarkdownBlock.parse("- One\n  more") == [.bulletList(["One"]), .paragraph("more")])
    }

    /// Nothing written is lost: text set in by hand keeps its indent; a cell keeps its escaped pipe and extra cells.
    @Test func indentsAndCellsAreKept() {
        #expect(
            MarkdownBlock.parse("Run:\n\n    if a:\n        b()") == [
                .paragraph("Run:"), .paragraph("    if a:\n        b()"),
            ])
        #expect(
            MarkdownBlock.parse("| A | B |\n|---|---|\n| `a \\| b` | c |\n| 1 | 2 | 3 |\n| 1 |") == [
                .table(header: ["A", "B"], rows: [["`a | b`", "c"], ["1", "2 | 3"], ["1", ""]])
            ])
    }

    /// While a table streams its source never shows: it appears with its first full row, then grows by whole rows.
    @Test func aStreamingTableGrowsByWholeRows() {
        let full = "Intro\n\n| A | B |\n|---|---|\n| one | two |\n| three | four |\n\nAfter"
        var rows = 0
        for end in full.indices {
            var document = MarkdownDocument()
            document.update(String(full[..<end]), streaming: true)
            for block in document.blocks {
                if case .paragraph(let text) = block { #expect(!text.source.contains("|")) }
                if case .table(_, let now) = block {
                    #expect(now.count >= max(rows, 1))
                    #expect(now.allSatisfy { $0.count == 2 })
                    rows = now.count
                }
            }
        }
        #expect(rows == 2)
    }

    /// A link to a passage keeps its key, and Read Aloud leaves it out; an address that opens a file is no link.
    @Test func aPassageLinkKeepsItsKey() {
        func links(_ source: String) -> [URL] {
            InlineMarkdown(source).pieces.flatMap { piece -> [URL] in
                guard case .text(let text) = piece else { return [] }
                return text.runs.compactMap(\.link)
            }
        }
        let source = "It takes 12 minutes. [p. 12](passage:3fa1c2.4)"
        #expect(links(source).map(PassageLink.key) == ["3fa1c2.4"])
        #expect(InlineMarkdown(source).spoken == "It takes 12 minutes.")
        #expect(links("[p. 12](file:///etc/hosts)").isEmpty)
    }

    /// A code block never loses a line as it streams in and closes.
    @Test func aStreamingCodeBlockOnlyGrows() {
        let full = "```swift\nlet a = 1\nlet b = 2\n```\n\nDone"
        var lines = 0
        for end in full.indices {
            var document = MarkdownDocument()
            document.update(String(full[..<end]), streaming: true)
            guard case .code(_, let code)? = document.blocks.first else { continue }
            let now = code.components(separatedBy: "\n").count
            #expect(now >= lines)
            lines = now
        }
        #expect(lines == 2)
    }

    @Test func anUnclosedFenceRunsToTheEnd() {
        #expect(MarkdownBlock.parse("```\nstreaming") == [.code(language: nil, code: "streaming")])
    }

    @MainActor @Test func formulasRenderAndBadOnesFail() {
        #expect(MathRenderer.image(latex: "\\frac{a}{b}", fontSize: 14, inline: false, dark: false) != nil)
        #expect(MathRenderer.image(latex: "\\frac{a}{", fontSize: 14, inline: false, dark: false) == nil)
    }
}
