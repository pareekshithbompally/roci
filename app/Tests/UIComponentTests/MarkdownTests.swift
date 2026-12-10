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

    /// While streaming, an open bold or code mark closes, a bare block marker waits for its word, code keeps its marks.
    @Test func openMarksAreHealedWhileTheyStream() {
        let cases = [
            ("**What", "**What**"), ("**What's done ", "**What's done**"), ("Say **", "Say "),
            ("Run `swift te", "Run `swift te`"), ("Done.\n**Next", "Done.\n**Next**"),
            ("```\nlet a = **b", "```\nlet a = **b"), ("**Done.** Then", "**Done.** Then"),
            ("Intro\n\n1. ", "Intro\n\n"), ("1. One\n2. ", "1. One\n"), ("1. One\n2", "1. One\n"),
            ("Next\n- ", "Next\n"), ("Next\n## ", "Next\n"), ("Code:\n```sw", "Code:\n"), ("Code:\n``", "Code:\n"),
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
