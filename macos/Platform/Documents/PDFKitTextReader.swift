import Client
import Foundation
import PDFKit

/// A PDF's text page by page, as PDFKit reads it. A scanned page has no text (an empty string).
final class PDFKitTextReader: PDFTextReader {
    func pages(path: String) throws -> [String] {
        // The backend calls from long-lived threads with no pool of their own: PDFKit's objects are freed here.
        try autoreleasepool {
            guard let document = PDFDocument(url: URL(filePath: path)) else {
                throw PlatformFailure.failed("PDFKit can't open it")
            }
            guard !document.isLocked else { throw PlatformFailure.failed("It's locked with a password") }
            return (0..<document.pageCount).map { index in
                autoreleasepool { document.page(at: index)?.string ?? "" }
            }
        }
    }
}
