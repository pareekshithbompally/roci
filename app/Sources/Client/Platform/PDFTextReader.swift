/// Reads a PDF's text page by page (PDFKit), for search. Throws `PlatformFailure`.
public protocol PDFTextReader: AnyObject, Sendable {
    func pages(path: String) throws -> [String]
}
