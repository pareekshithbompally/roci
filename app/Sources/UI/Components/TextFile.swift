import SwiftUI
import UniformTypeIdentifiers

/// Text to save through the system's save panel (`fileExporter`), as the type it is written in.
public struct TextFile: FileDocument {
    public static let readableContentTypes: [UTType] = [.plainText]
    /// Plain text covers Markdown (it conforms); JSON is its own type.
    public static let writableContentTypes: [UTType] = [.plainText, .json]
    public let text: String
    public let contentType: UTType

    public init(_ text: String, contentType: UTType) {
        self.text = text
        self.contentType = contentType
    }

    public init(configuration: ReadConfiguration) throws {
        text = String(decoding: configuration.file.regularFileContents ?? Data(), as: UTF8.self)
        contentType = configuration.contentType
    }

    public func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: Data(text.utf8))
    }
}
