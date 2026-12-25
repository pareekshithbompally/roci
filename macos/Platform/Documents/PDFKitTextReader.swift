import AppKit
import Client
import Foundation
import ImageIO
import PDFKit
import UniformTypeIdentifiers
import Vision

/// Documents' text for search: PDFs by PDFKit, scans and images by Vision OCR, Word, RTF, HTML and ODT by AppKit.
final class PDFKitTextReader: PDFTextReader {
    /// How much larger than its points a scanned page is drawn for OCR.
    private static let scanScale: CGFloat = 2

    func pages(path: String) throws -> [String] {
        try Self.readPages(path) { page in
            let text = page.string ?? ""
            return text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? Self.scan(page) : text
        }
    }

    func notes(path: String) throws -> [String] {
        try Self.readPages(path) { page in
            page.annotations.filter { ["Text", "FreeText"].contains($0.type) }.compactMap(\.contents)
                .filter { !$0.isEmpty }.joined(separator: "\n")
        }
    }

    /// `read` over a PDF's pages in order.
    private static func readPages(_ path: String, _ read: (PDFPage) -> String) throws -> [String] {
        // The backend calls from long-lived threads with no pool of their own: PDFKit's objects are freed here.
        try autoreleasepool {
            guard let document = PDFDocument(url: URL(filePath: path)) else {
                throw PlatformFailure.failed("PDFKit can't open it")
            }
            guard !document.isLocked else { throw PlatformFailure.failed("It's locked with a password") }
            return (0..<document.pageCount).map { index in
                autoreleasepool { document.page(at: index).map(read) ?? "" }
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

    func picture(path: String, page: UInt32?, maxSide: UInt32) throws -> Data {
        try autoreleasepool {
            let url = URL(filePath: path)
            let image =
                try page.map { try Self.drawPage(url, number: Int($0), maxSide: CGFloat(maxSide)) }
                ?? Self.drawImage(url, maxSide: CGFloat(maxSide))
            guard let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else {
                throw PlatformFailure.failed("The picture can't be saved as PNG")
            }
            return png
        }
    }

    /// A PDF page (from 1) drawn to fit `maxSide`.
    private static func drawPage(_ url: URL, number: Int, maxSide: CGFloat) throws -> CGImage {
        // PDFKit raises for a page the file no longer has.
        guard let document = PDFDocument(url: url), (1...max(document.pageCount, 1)).contains(number),
            let page = document.page(at: number - 1)
        else {
            throw PlatformFailure.failed("PDFKit can't open page \(number)")
        }
        let size = page.bounds(for: .mediaBox).size
        guard let image = draw(page, scale: maxSide / max(size.width, size.height)) else {
            throw PlatformFailure.failed("The page can't be drawn")
        }
        return image
    }

    /// A PDF page drawn at `scale` times its size in points.
    private static func draw(_ page: PDFPage, scale: CGFloat) -> CGImage? {
        let size = page.bounds(for: .mediaBox).size
        let image = page.thumbnail(of: CGSize(width: size.width * scale, height: size.height * scale), for: .mediaBox)
        return image.cgImage(forProposedRect: nil, context: nil, hints: nil)
    }

    /// An image file (any format ImageIO reads, HEIC included) scaled to fit `maxSide`, never up.
    private static func drawImage(_ url: URL, maxSide: CGFloat) throws -> CGImage {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: maxSide,
        ]
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
            let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        else { throw PlatformFailure.failed("The image can't be read") }
        return image
    }

    /// A page with no text layer, drawn and read by OCR; empty when it can't be.
    private static func scan(_ page: PDFPage) -> String {
        guard let image = draw(page, scale: scanScale) else { return "" }
        return (try? recognize(image)) ?? ""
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
