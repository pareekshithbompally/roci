import Foundation

/// Reads documents that aren't plain text, for search: a PDF page by page, anything else whole. Throws `PlatformFailure`.
public protocol PDFTextReader: AnyObject, Sendable {
    func pages(path: String) throws -> [String]
    /// What is written on each page in notes and text boxes; empty for a page with none.
    func notes(path: String) throws -> [String]
    func text(path: String) throws -> String
    /// A PDF page (from 1) or an image (`page` nil) as PNG data, its longer side at most `maxSide` pixels.
    func picture(path: String, page: UInt32?, maxSide: UInt32) throws -> Data
}
