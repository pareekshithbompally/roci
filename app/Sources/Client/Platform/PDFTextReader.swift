/// Reads documents that aren't plain text, for search: a PDF page by page, anything else whole. Throws `PlatformFailure`.
public protocol PDFTextReader: AnyObject, Sendable {
    func pages(path: String) throws -> [String]
    func text(path: String) throws -> String
}
