import SwiftUI
import Testing

@testable import UI

/// What keeps a streaming reply still, whatever it is made of: laid out line by line, it only ever grows.
@MainActor @Suite struct StreamingHeightTests {
    private static let reply = #"""
        # Which database fits a desktop app

        Pick **SQLite** for one person's data, and `Postgres` when many people write at once. The sum $x_{i}$ stays small.
        ## Why it matters
        - **Setup cost**: nothing to install, nothing to run, nothing to keep patched on somebody else's computer
        - One file
        * [The docs](https://example.com/a_b) say the same in many more words than anybody needs to read today

        1. Start with one file and a single writer, then measure it under the load you really expect to see
        2. Move later

           Only when the numbers ask for it.

        > A quote that runs a little long to show how it wraps across the column's width while it arrives.

        ```swift
        let store = try Store(path: "roci.db")

        // A long line scrolls sideways, so it never wraps however many words somebody decides to write in it.
        store.open()
        ```

        | Factor | What the sources report |
        |---|---|
        | **Cost** | Lower than last year's, and most of what is left goes on storage nobody has looked at |
        | Speed | Fine |

        $$
        \frac{a}{b}
        $$

        ```math
        \frac{a + b}{c + d} + \sum_{i = 1}^{n} x_i
        ```

        ---

        ### A pragmatic sequence
        - [ ] Swap cost
        - [x] It earns its place

        Done.
        """#

    @Test(arguments: [320.0, 520.0, 760.0]) func aReplyOnlyGrowsAsItArrives(width: Double) {
        var document = MarkdownDocument()
        var tallest = 0.0
        let ends =
            Self.reply.indices.filter { Self.reply[$0] == "\n" } + [Self.reply.index(before: Self.reply.endIndex)]
        for end in ends {
            document.update(String(Self.reply[...end]), streaming: true)
            let height = Self.height(of: MarkdownView(document, edge: .init(ages: [])), width: width)
            #expect(height >= tallest, "lost \(tallest - height) pt after: \(Self.reply[...end].suffix(40))")
            tallest = height
        }
        #expect(Self.height(of: MarkdownView(Self.reply), width: width) == tallest, "moved when it finished")
    }

    private static func height(of view: MarkdownView, width: Double) -> Double {
        NSHostingView(rootView: view.frame(width: width)).fittingSize.height
    }
}
