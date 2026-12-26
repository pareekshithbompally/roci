#if os(macOS)
    import AppKit
    import SwiftUI

    /// A text file as written, in the reading column, gone to `place` each time it is opened there.
    struct TextReader: View {
        let url: URL
        let place: DocumentPlace?
        let bottomInset: CGFloat
        /// Nil until read, so the reader never shows an empty file first.
        @State private var text: String?

        var body: some View {
            Group {
                if let text {
                    TextReaderHost(text: text, place: place, bottomInset: bottomInset)
                } else {
                    Color.clear
                }
            }
            .task(id: url) { text = await DocumentView.text(of: url) }
        }
    }

    private struct TextReaderHost: NSViewRepresentable {
        let text: String
        let place: DocumentPlace?
        let bottomInset: CGFloat

        func makeNSView(context: Context) -> NSScrollView {
            let scroll = NSScrollView()
            scroll.drawsBackground = false
            scroll.hasVerticalScroller = true
            scroll.autohidesScrollers = true
            scroll.documentView = PlacedTextView.make()
            return scroll
        }

        func updateNSView(_ scroll: NSScrollView, context: Context) {
            guard let view = scroll.documentView as? PlacedTextView else { return }
            scroll.insetScrolling(bottom: bottomInset)
            view.show(text)
            view.place = place
        }
    }

    /// The system's text view, read only, which goes to its place once it has a size to go there in.
    private final class PlacedTextView: ReadingTextView {
        var place: DocumentPlace? {
            didSet {
                guard place != oldValue else { return }
                isPlaced = false
                needsLayout = true
            }
        }
        private var isPlaced = true
        /// The words highlighted now.
        private var marked: NSRange?

        static func make() -> PlacedTextView {
            let view = PlacedTextView(usingTextLayoutManager: true)
            view.isEditable = false
            view.drawsBackground = false
            view.textContainer?.lineFragmentPadding = 0
            view.textContainer?.widthTracksTextView = true
            view.isVerticallyResizable = true
            view.autoresizingMask = .width
            view.maxSize = CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
            return view
        }

        func show(_ text: String) {
            guard string != text else { return }
            marked = nil
            textStorage?.setAttributedString(
                NSAttributedString(
                    string: text, attributes: ProseWords.attributes(Typography.code, color: Palette.primaryText)))
        }

        /// The words stay in the page's column, centred, however wide the view is.
        override func setFrameSize(_ size: NSSize) {
            super.setFrameSize(size)
            let side = max(Layout.sectionGap, (size.width - Layout.pageColumn) / 2)
            if textContainerInset.width != side {
                textContainerInset = NSSize(width: side, height: Layout.sectionGap)
            }
        }

        override func layout() {
            super.layout()
            guard !isPlaced, let scroll = enclosingScrollView, !scroll.contentView.bounds.isEmpty else { return }
            isPlaced = true
            showPlace(in: scroll)
        }

        private func showPlace(in scroll: NSScrollView) {
            if let marked { textStorage?.removeAttribute(.backgroundColor, range: marked) }
            marked = place?.quoteRange(in: string)
            guard let marked, let words = textRange(of: marked), let manager = textLayoutManager else { return }
            textStorage?.addAttribute(.backgroundColor, value: Palette.noteHighlight, range: marked)
            // What is above is only estimated until it is laid out.
            if let above = NSTextRange(location: manager.documentRange.location, end: words.endLocation) {
                manager.ensureLayout(for: above)
            }
            sizeToFit()
            guard let line = lines(of: marked).first else { return }
            var shown = scroll.contentView.bounds
            shown.origin.y = line.minY + textContainerOrigin.y - Layout.sectionGap
            scroll.contentView.scroll(to: scroll.contentView.constrainBoundsRect(shown).origin)
            scroll.reflectScrolledClipView(scroll.contentView)
        }
    }

    #Preview("Text reader", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        TextReader(
            url: URL(filePath: "/System/Library/CoreServices/SystemVersion.plist"),
            place: DocumentPlace(page: nil, quote: "<key>ProductName</key> <string>macOS</string>"), bottomInset: .zero)
    }
#endif
