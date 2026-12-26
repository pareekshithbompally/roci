#if os(macOS)
    import PDFKit

    /// Words on a PDF's pages as boxes in each page's points, one to a line: selected, or cited by a chat's source.
    struct WordBoxes: Equatable {
        struct OnPage: Equatable {
            let page: PDFPage
            let lines: [CGRect]
        }

        let pages: [OnPage]

        init(_ lines: [CGRect], on page: PDFPage) {
            pages = [OnPage(page: page, lines: lines)]
        }

        init(_ words: PDFSelection) {
            let lines = words.selectionsByLine()
            pages = words.pages.map { page in
                let boxes = lines.filter { $0.pages.contains(page) }.map { $0.bounds(for: page) }
                return OnPage(page: page, lines: boxes.filter { !$0.isEmpty })
            }
        }

        func lines(on page: PDFPage) -> [CGRect] { pages.first { $0.page === page }?.lines ?? [] }

        /// All of them on `page` in one box; nil when none is there.
        func box(on page: PDFPage) -> CGRect? {
            let lines = lines(on: page)
            return lines.first.map { lines.reduce($0) { $0.union($1) } }
        }
    }
#endif
