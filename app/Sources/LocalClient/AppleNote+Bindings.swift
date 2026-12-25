import Bindings
import Client
import Foundation

extension AppleNote {
    var bindings: Bindings.AppleNote { Bindings.AppleNote(id: id, title: title, text: text) }
}

extension NoteWording {
    var bindings: Bindings.NoteWording {
        Bindings.NoteWording(headings: headings.bindings, date: date, openLink: openLink)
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
        case .chapter(let index): .chapter(index: UInt32(index))
        }
    }
}
