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

    /// Code with a language comes back coloured in the Palette's syntax roles (one known is used, one unknown guessed, as
    /// on Markdown pages); with none, it shows plain.
    @Test func codeIsColouredByItsLanguageAndPlainWithoutOne() async {
        let colored = await CodeHighlighter.colored("let answer = 42 // the answer", language: "swift")
        #expect((colored?.runs.count ?? 0) > 1)
        #expect(colored.map { String($0.characters) } == "let answer = 42 // the answer")
        #expect(await CodeHighlighter.colored("x", language: nil) == nil)
    }

    /// While streaming, an open mark closes, a link shows as its words, a bare block marker waits for its word, code keeps
    /// its marks: nothing shows as raw Markdown and then reflows.
    @Test func openMarksAreHealedWhileTheyStream() {
        let cases = [
            ("**What", "**What**"), ("**What's done ", "**What's done**"), ("Say **", "Say "),
            ("Run `swift te", "Run `swift te`"), ("Done.\n**Next", "Done.\n**Next**"),
            ("```\nlet a = **b", "```\nlet a = **b"), ("**Done.** Then", "**Done.** Then"),
            ("Intro\n\n1. ", "Intro\n\n"), ("1. One\n2. ", "1. One\n"), ("1. One\n2", "1. One\n"),
            ("Next\n- ", "Next\n"), ("Next\n## ", "Next\n"), ("Code:\n```sw", "Code:\n"), ("Code:\n``", "Code:\n"),
            // Italic, strike and nested marks close; a mark inside a word opens nothing.
            ("Hello *it", "Hello *it*"), ("Hello _it", "Hello _it_"), ("a ~~strike", "a ~~strike~~"),
            ("**bold and *nested", "**bold and *nested***"), ("**bold*", "**bold**"), ("use `", "use "),
            ("snake_case_na", "snake_case_na"), ("2*3", "2*3"), ("Hello `a` and `b", "Hello `a` and `b`"),
            // A link shows as its words, its address closed once begun; an image waits whole; a citation as written.
            ("see [docs](https://exa", "see [docs](https://exa)"), ("see [docs", "see docs"), ("see [docs]", "see docs"),
            ("**see [docs](https://exa", "**see [docs](https://exa)**"), ("an ![img](http://x", "an"),
            ("cite [1", "cite [1"), ("trail \\", "trail "),
            // A rule, an underline or a task's box waits for what it is.
            ("Next\n--", "Next\n"), ("Next\n==", "Next\n"), ("Next\n- [ ]", "Next\n"),
        ]
        for (streamed, shown) in cases {
            #expect(MarkdownDocument.healed(streamed) == shown, "\(streamed)")
        }
    }

    /// A finished reply's follow-ups arrive on its own stream after it ends, whenever they come, and show on it; the
    /// chat is free for the next question meanwhile.
    @Test func displayMathParses() {
        #expect(MarkdownBlock.parse("$$E = mc^2$$") == [.math("E = mc^2")])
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
        #expect(marked { $0.backgroundColor != nil } == sentence)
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

    @Test func inlineMathFollowsPandocsRule() {
        #expect(InlineMath.split("Area is $\\pi r^2$ here") == [.text("Area is "), .math("\\pi r^2"), .text(" here")])
        #expect(InlineMath.split("It costs $5 and $10") == [.text("It costs $5 and $10")])
        #expect(InlineMath.split("Use \\(x+1\\) now") == [.text("Use "), .math("x+1"), .text(" now")])
        #expect(InlineMath.split("$ not math $") == [.text("$ not math $")])
    }

    @MainActor @Test func formulasRenderAndBadOnesFail() {
        #expect(MathRenderer.image(latex: "\\frac{a}{b}", fontSize: 14, inline: false, dark: false) != nil)
        #expect(MathRenderer.image(latex: "\\frac{a}{", fontSize: 14, inline: false, dark: false) == nil)
    }
}
