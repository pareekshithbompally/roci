import Foundation
import UniformTypeIdentifiers

/// How Copy and Export write a meeting (Rust renders the text).
public enum MeetingExport {
    public enum Format: CaseIterable, Sendable {
        case markdown, plainText, json

        public var contentType: UTType {
            switch self {
            case .markdown: UTType(filenameExtension: "md") ?? .plainText
            case .plainText: .plainText
            case .json: .json
            }
        }

        public var title: String {
            switch self {
            case .markdown: String(localized: "Markdown")
            case .plainText: String(localized: "Plain Text")
            case .json: String(localized: "JSON")
            }
        }
    }

    public enum Part: Sendable {
        case summary, transcript, all
        /// One chapter, by its place: its title, its line and its transcript.
        case chapter(Int)
    }
}
