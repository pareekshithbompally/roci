import Foundation
import PDFKit
import UniformTypeIdentifiers

extension URL {
    /// The file's media type by its extension, as the backend records it; `application/octet-stream` when unknown.
    public var mediaType: String {
        UTType(filenameExtension: pathExtension)?.preferredMIMEType ?? "application/octet-stream"
    }

    /// Whether it is a recording an import takes as a meeting: WAV, or audio converted to it first.
    public var isImportableRecording: Bool {
        WAVConverter.isWAV(self) || WAVConverter.convertibleExtensions.contains(pathExtension.lowercased())
    }

    public var isImage: Bool {
        UTType(filenameExtension: pathExtension).map { $0.conforms(to: .image) } ?? false
    }

    public var isPDF: Bool {
        UTType(filenameExtension: pathExtension).map { $0.conforms(to: .pdf) } ?? false
    }

    /// Knowledge can also search it as pictures: a PDF's pages, or an image.
    public var canBePictured: Bool { isPDF || isImage }

    /// How many pictures it makes: a PDF's pages (read with the file opened for reading), one for an image.
    public var pictureCount: Int {
        guard isPDF else { return isImage ? 1 : 0 }
        let opened = startAccessingSecurityScopedResource()
        defer { if opened { stopAccessingSecurityScopedResource() } }
        return PDFDocument(url: self)?.pageCount ?? 0
    }
}
