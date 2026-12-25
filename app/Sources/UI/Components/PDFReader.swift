import PDFKit
import SwiftUI

/// A PDF, fitted to the width, gone to `place` each time it is opened there; the reader scrolls freely after.
struct PDFReader: NSViewRepresentable {
    let url: URL
    let place: DocumentPlace?
    let bottomInset: CGFloat

    func makeNSView(context: Context) -> PlacedPDFView {
        let view = PlacedPDFView()
        view.autoScales = true
        view.backgroundColor = .clear
        return view
    }

    func updateNSView(_ view: PlacedPDFView, context: Context) {
        view.insetScrolling(bottom: bottomInset)
        if view.document?.documentURL != url { view.document = PDFDocument(url: url) }
        view.place = place
    }
}

/// The system's PDF view, which goes to its place once it has a size to go there in.
final class PlacedPDFView: PDFView {
    var place: DocumentPlace? {
        didSet {
            guard place != oldValue else { return }
            isPlaced = false
            needsLayout = true
        }
    }
    private var isPlaced = true

    override func layout() {
        super.layout()
        guard !isPlaced, !bounds.isEmpty else { return }
        isPlaced = true
        showPlace()
    }

    /// The quote highlighted as PDFKit marks a search's match (never written to the file), or its page alone.
    private func showPlace() {
        highlightedSelections = nil
        guard let place, let number = place.page, let page = document?.page(at: number - 1) else { return }
        guard let range = place.quoteRange(in: page.string ?? ""), let words = page.selection(for: range) else {
            return go(to: page)
        }
        words.color = Palette.paperHighlight
        highlightedSelections = [words]
        go(to: words)
    }
}
