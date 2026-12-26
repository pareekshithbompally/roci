#if os(macOS)
    import QuickLookUI
    import SwiftUI

    /// The one reader of a file that isn't written in: text (`isText`) at `place`, anything else in Quick Look (a PDF: `PDFMarkupView`).
    public struct DocumentView: View {
        private let url: URL
        private let isText: Bool
        private let place: DocumentPlace?

        public init(url: URL, isText: Bool, place: DocumentPlace? = nil) {
            self.url = url
            self.isText = isText
            self.place = place
        }

        public var body: some View {
            if isText {
                UnderBottomBar { TextReader(url: url, place: place, bottomInset: $0) }
            } else {
                UnderBottomBar { QuickLookReader(url: url, bottomInset: $0) }
            }
        }

        /// Whether the file is Markdown: by its media type, or its extension when that is generic.
        public static func isMarkdown(url: URL, mediaType: String) -> Bool {
            mediaType == "text/markdown" || url.pathExtension.lowercased() == "md"
        }

        /// The text file's words, read off the main actor; empty when it can't be read.
        @concurrent public static func text(of url: URL) async -> String {
            (try? String(contentsOf: url, encoding: .utf8)) ?? ""
        }
    }

    /// Any other file in Quick Look's own preview.
    private struct QuickLookReader: NSViewRepresentable {
        let url: URL
        let bottomInset: CGFloat

        func makeNSView(context: Context) -> QLPreviewView {
            QLPreviewView(frame: .zero, style: .normal) ?? QLPreviewView()
        }

        func updateNSView(_ view: QLPreviewView, context: Context) {
            if (view.previewItem as? URL) != url { view.previewItem = url as NSURL }
            view.insetScrolling(bottom: bottomInset)
        }
    }

    /// An AppKit reader drawn on under the page's dock, as a SwiftUI scroll is; `content` gets the dock's height to scroll clear.
    struct UnderBottomBar<Content: View>: View {
        @ViewBuilder let content: (CGFloat) -> Content

        var body: some View {
            GeometryReader { proxy in
                content(proxy.safeAreaInsets.bottom).ignoresSafeArea(.container, edges: .bottom)
            }
        }
    }

    extension NSView {
        /// Gives the first scroll view inside this view room at its bottom, under a bar drawn over it.
        func insetScrolling(bottom: CGFloat) {
            guard let scroll = firstScrollView, scroll.contentInsets.bottom != bottom else { return }
            scroll.automaticallyAdjustsContentInsets = false
            scroll.contentInsets = NSEdgeInsets(top: .zero, left: .zero, bottom: bottom, right: .zero)
            scroll.scrollerInsets = scroll.contentInsets
        }

        private var firstScrollView: NSScrollView? {
            if let scroll = self as? NSScrollView { return scroll }
            return subviews.lazy.compactMap(\.firstScrollView).first
        }
    }

    #Preview("Document view", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        DocumentView(
            url: URL(filePath: "/System/Library/CoreServices/SystemVersion.plist"), isText: true)
    }
#endif
