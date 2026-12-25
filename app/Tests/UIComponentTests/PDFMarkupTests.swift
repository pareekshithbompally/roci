import AppKit
import PDFKit
import Testing

@testable import UI

/// Marks go into the person's own file, so none may be lost, changed unasked, or leave it half written.
@MainActor @Suite struct PDFMarkupTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
    private let file: URL
    private let look = MarkupLook(highlight: .green, border: .red, fill: .yellow, lineWidth: 3, textSize: 20)

    init() throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        file = folder.appending(path: "plan.pdf")
        var sheet = CGRect(x: 0, y: 0, width: 612, height: 792)
        let context = try #require(CGContext(file as CFURL, mediaBox: &sheet, nil))
        context.beginPDFPage(nil)
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        NSAttributedString(string: "Revenue rose in the third quarter.\nCosts fell.").draw(at: CGPoint(x: 72, y: 600))
        context.endPDFPage()
        context.closePDF()
    }

    private func open(onChange: @escaping @MainActor () -> Void = {}) -> PDFMarkup {
        PDFMarkup(url: file, look: look, onChange: onChange, onLook: { _ in })
    }

    /// Saves as the app does: a draft, checked, in the file's place.
    private func save(_ markup: PDFMarkup) throws {
        let draft = folder.appending(path: "plan.saving")
        try markup.write(to: draft)
        _ = try FileManager.default.replaceItemAt(file, withItemAt: draft)
        markup.drafted()
    }

    // T1: moving a text box after its file was reopened turned its words small and black, in a black frame.
    @Test func aReopenedTextBoxKeepsItsLookWhenMoved() throws {
        let first = open()
        let box = PDFAnnotation.textBox(at: CGPoint(x: 100, y: 300), look: look)
        box.contents = "Check this"
        first.add(box, to: try #require(first.document?.page(at: 0)))
        try save(first)

        let again = open()
        let canvas = MarkupCanvas(again)
        let kept = try #require(again.document?.page(at: 0)?.annotations.first)
        canvas.change(kept) { $0.bounds.origin.y -= 50 }
        let state = MarkState(kept)
        #expect(state.font?.pointSize == 20)
        #expect(state.fontColor?.usingColorSpace(.sRGB)?.redComponent ?? 0 > 0.9)
        #expect(state.lineWidth == 0)
    }

    // T2: every kind of mark is in the file after a save, and a change undone is as it was.
    @Test func marksAreSavedAndUndone() throws {
        var asked = 0
        let markup = open { asked += 1 }
        let page = try #require(markup.document?.page(at: 0))
        let ends = (CGPoint(x: 50, y: 50), CGPoint(x: 150, y: 120))
        let marks = [
            PDFAnnotation.marking([CGRect(x: 72, y: 600, width: 90, height: 12)], as: .green),
            .drawing([ends.0, ends.1, CGPoint(x: 90, y: 60)], look: look),
            .shape(.oval, from: ends.0, to: ends.1, look: look), .shape(.arrow, from: ends.0, to: ends.1, look: look),
            .note(at: ends.1),
        ]
        for mark in marks { markup.add(try #require(mark), to: page) }
        #expect(asked == marks.count)
        try save(markup)
        #expect(!markup.hasUnsaved)
        let kept = try #require(PDFDocument(url: file)?.page(at: 0)?.annotations)
        #expect(kept.map(\.type) == ["Highlight", "Ink", "Circle", "Line", "Text"])
        #expect(kept.first.flatMap(HighlightMark.init) == .green)

        let oval = try #require(marks[2])
        let before = MarkState(oval)
        MarkupCanvas(markup).change(oval) {
            $0.wear(MarkupLook(highlight: .blue, border: nil, fill: nil, lineWidth: 1, textSize: 11))
        }
        #expect(MarkState(oval) != before)
        markup.undo.undo()
        #expect(MarkState(oval) == before)
        #expect(markup.hasUnsaved)
    }

    // T4: a source on a scanned page opened the page with nothing highlighted, or with whole lines around the quote.
    @Test func aQuoteOnAScanIsABoxToALine() {
        let words = [("It", 0), ("takes", 0), ("12", 1), ("minutes.", 1), ("Call", 1)].enumerated().map { place, word in
            ScannedWord(text: word.0, line: word.1, box: CGRect(x: place * 10, y: -word.1 * 20, width: 8, height: 12))
        }
        #expect(
            DocumentPlace(page: 1, quote: "takes\n12 minutes.").lines(in: words) == [
                CGRect(x: 10, y: 0, width: 8, height: 12), CGRect(x: 20, y: -20, width: 18, height: 12),
            ])
        #expect(DocumentPlace(page: 1, quote: "13 minutes").lines(in: words).isEmpty)
    }

    // T3: a save that can't be written leaves the file as it was and the marks still to save.
    @Test func aFailedSaveLosesNothing() throws {
        let markup = open()
        let before = try Data(contentsOf: file)
        markup.add(.note(at: CGPoint(x: 90, y: 90)), to: try #require(markup.document?.page(at: 0)))
        #expect(throws: (any Error).self) { try markup.write(to: folder.appending(path: "missing/plan.saving")) }
        #expect(markup.hasUnsaved)
        #expect(try Data(contentsOf: file) == before)
    }
}
