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
            PDFReader(url: url, page: page)
        } else if isText {
            TextReader(url: url, isMarkdown: mediaType == "text/markdown" || url.pathExtension.lowercased() == "md")
        } else {
            QuickLookReader(url: url)
        }
    }
}

/// A PDF, fitted to the width, opened at `page` (from 1) once; the reader scrolls freely after.
private struct PDFReader: NSViewRepresentable {
    let url: URL
    let page: Int?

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
    @State private var text = ""

    var body: some View {
        Group {
            if isMarkdown {
                MarkdownReader(text)
            } else {
                ScrollView {
                    Text(text).font(Typography.code).textSelection(.enabled)
                        .frame(maxWidth: Layout.pageColumn, alignment: .leading)
                        .padding(Layout.sectionGap)
                        .frame(maxWidth: .infinity)
                }
                .scrollEdgeFade(top: Layout.pageScrollFade, bottom: Layout.scrollFade)
            }
        }
        .task(id: url) { text = await Self.read(url) }
    }

    /// The file's text, read off the main actor.
    @concurrent private static func read(_ url: URL) async -> String {
        (try? String(contentsOf: url, encoding: .utf8)) ?? ""
    }
}

/// Any other file in Quick Look's own preview.
private struct QuickLookReader: NSViewRepresentable {
    let url: URL

    func makeNSView(context: Context) -> QLPreviewView {
        QLPreviewView(frame: .zero, style: .normal) ?? QLPreviewView()
    }

    func updateNSView(_ view: QLPreviewView, context: Context) {
        if (view.previewItem as? URL) != url { view.previewItem = url as NSURL }
    }
}

#Preview("Document view", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    DocumentView(
        url: URL(filePath: "/System/Library/CoreServices/SystemVersion.plist"), mediaType: "application/xml",
        isText: true)
}
