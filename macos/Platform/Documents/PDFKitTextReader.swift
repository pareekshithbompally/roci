import AppKit
import Client
import Foundation
import PDFKit
import UniformTypeIdentifiers
import Vision

/// Documents' text for search: PDFs by PDFKit, scans and images by Vision OCR, Word, RTF, HTML and ODT by AppKit.
final class PDFKitTextReader: PDFTextReader {
    /// How much larger than its points a scanned page is drawn for OCR.
    private static let scanScale: CGFloat = 2

    func pages(path: String) throws -> [String] {
        // The backend calls from long-lived threads with no pool of their own: PDFKit's objects are freed here.
        try autoreleasepool {
            guard let document = PDFDocument(url: URL(filePath: path)) else {
                throw PlatformFailure.failed("PDFKit can't open it")
            }
            guard !document.isLocked else { throw PlatformFailure.failed("It's locked with a password") }
            return (0..<document.pageCount).map { index in
                autoreleasepool {
                    guard let page = document.page(at: index) else { return "" }
                    let text = page.string ?? ""
                    return text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? Self.scan(page) : text
                }
            }
        }
    }

    func text(path: String) throws -> String {
        try autoreleasepool {
            let url = URL(filePath: path)
            if let image = NSImage(contentsOf: url)?.cgImage(forProposedRect: nil, context: nil, hints: nil) {
                return try Self.recognize(image)
            }
            // HTML is read by WebKit, which works only on the main thread (the backend calls from its own).
            let convert = { try NSAttributedString(url: url, options: [:], documentAttributes: nil).string }
            do {
                let isHTML = UTType(filenameExtension: url.pathExtension)?.conforms(to: .html) ?? false
                return try isHTML ? DispatchQueue.main.sync(execute: convert) : convert()
            } catch {
                throw PlatformFailure.failed("It can't be converted to text")
            }
        }
    }

    /// A page with no text layer, drawn and read by OCR; empty when it can't be.
    private static func scan(_ page: PDFPage) -> String {
        let size = page.bounds(for: .mediaBox).size
        let scaled = CGSize(width: size.width * scanScale, height: size.height * scanScale)
        let image = page.thumbnail(of: scaled, for: .mediaBox)
        guard let cgImage = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return "" }
        return (try? recognize(cgImage)) ?? ""
    }

    /// The text Vision reads in an image, line by line.
    private static func recognize(_ image: CGImage) throws -> String {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = true
        try VNImageRequestHandler(cgImage: image).perform([request])
        return (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
    }
}
