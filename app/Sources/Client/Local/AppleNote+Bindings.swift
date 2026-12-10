import Bindings
import Foundation

extension AppleNote {
    init(_ value: Bindings.AppleNote) {
        self.init(
            folder: value.folder, tag: value.tag, title: value.title, createdAt: Date(unixMs: value.createdAt),
            headHtml: value.headHtml, bodyHtml: value.bodyHtml)
    }
}

extension NoteHeadings {
    var bindings: Bindings.NoteHeadings {
        Bindings.NoteHeadings(
            summary: summary, keyPoints: keyPoints, decisions: decisions, actionItems: actionItems,
            nextSteps: nextSteps, chapters: chapters, transcript: transcript)
    }
}

extension MeetingExport.Format {
    var bindings: Bindings.ExportFormat {
        switch self {
        case .markdown: .markdown
        case .plainText: .plainText
        case .json: .json
        }
    }
}

extension MeetingExport.Part {
    var bindings: Bindings.ExportPart {
        switch self {
        case .summary: .summary
        case .transcript: .transcript
        case .all: .all
        }
    }
}
