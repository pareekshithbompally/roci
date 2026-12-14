import PDFKit
import QuickLookUI
import SwiftUI

/// The one reader every screen uses: a PDF in PDFKit at `page`, text (`isText`) as written, anything else in Quick Look.
public struct DocumentView: View {
    private let url: URL
    private let mediaType: String
    private let isText: Bool
    private let page: Int?

    public init(url: URL, mediaType: String, isText: Bool, page: Int? = nil) {
        self.url = url
        self.mediaType = mediaType
        self.isText = isText
        self.page = page
    }

    public var body: some View {
        if mediaType == "application/pdf" {
            UnderBottomBar { PDFReader(url: url, page: page, bottomInset: $0) }
        } else if isText {
            TextReader(url: url, isMarkdown: Self.isMarkdown(url: url, mediaType: mediaType))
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

/// A PDF, fitted to the width, opened at `page` (from 1) once; the reader scrolls freely after.
private struct PDFReader: NSViewRepresentable {
    let url: URL
    let page: Int?
    let bottomInset: CGFloat

    /// The document and page last opened, so an update that changes neither leaves the reader where it is.
    final class Coordinator {
        var opened: (url: URL, page: Int?)?
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> PDFView {
        let view = PDFView()
        view.autoScales = true
        view.backgroundColor = .clear
        return view
    }

    func updateNSView(_ view: PDFView, context: Context) {
        view.insetScrolling(bottom: bottomInset)
        if let opened = context.coordinator.opened, opened.url == url, opened.page == page { return }
        context.coordinator.opened = (url, page)
        if view.document?.documentURL != url { view.document = PDFDocument(url: url) }
        if let page, let target = view.document?.page(at: page - 1) { view.go(to: target) }
    }
}

/// A text file in the reading column: Markdown as notes show it (`MarkdownReader`, its own scroll), the rest as written.
private struct TextReader: View {
    let url: URL
    let isMarkdown: Bool
    /// Nil until read, so the reader never shows an empty file first.
    @State private var text: String?

    var body: some View {
        Group {
            if let text, isMarkdown {
                MarkdownReader(text, document: url.path)
            } else if let text {
                ScrollView {
                    Text(text).font(Typography.code).textSelection(.enabled)
                        .frame(maxWidth: Layout.pageColumn, alignment: .leading)
                        .padding(Layout.sectionGap)
                        .frame(maxWidth: .infinity)
                }
                .scrollEdgeFade()
            } else {
                Color.clear
            }
        }
        .task(id: url) { text = await DocumentView.text(of: url) }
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
private struct UnderBottomBar<Content: View>: View {
    @ViewBuilder let content: (CGFloat) -> Content

    var body: some View {
        GeometryReader { proxy in
            content(proxy.safeAreaInsets.bottom).ignoresSafeArea(.container, edges: .bottom)
        }
    }
}

extension NSView {
    /// Gives the first scroll view inside this view room at its bottom, under a bar drawn over it.
    fileprivate func insetScrolling(bottom: CGFloat) {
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
        url: URL(filePath: "/System/Library/CoreServices/SystemVersion.plist"), mediaType: "application/xml",
        isText: true)
}
