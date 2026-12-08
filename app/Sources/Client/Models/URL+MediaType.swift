import Foundation
import UniformTypeIdentifiers

extension URL {
    /// The file's media type by its extension, as the backend records it; `application/octet-stream` when unknown.
    public var mediaType: String {
        UTType(filenameExtension: pathExtension)?.preferredMIMEType ?? "application/octet-stream"
    }

    /// Whether the file is a recording (sound or video), which comes in as a meeting.
    public var isRecording: Bool {
        UTType(filenameExtension: pathExtension).map { $0.conforms(to: .audiovisualContent) } ?? false
    }
}
