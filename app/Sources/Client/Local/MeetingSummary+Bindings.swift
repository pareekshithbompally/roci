import Bindings
import Foundation

extension MeetingSummary {
    init(_ value: Bindings.Summary) {
        self.init(
            overview: value.overview, keyPoints: value.keyPoints, decisions: value.decisions,
            nextSteps: value.nextSteps, filledNotes: value.filledNotes.map { FilledNote(note: $0.note, text: $0.text) },
            updatedAt: Date(unixMs: value.updatedAt))
    }
}
