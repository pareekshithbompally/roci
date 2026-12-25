import Bindings
import Client
import Foundation

extension MeetingSummary {
    init(_ value: Bindings.Summary) {
        self.init(
            overview: value.overview, keyPoints: value.keyPoints, decisions: value.decisions,
            nextSteps: value.nextSteps, filledNotes: value.filledNotes.map { FilledNote(note: $0.note, text: $0.text) },
            chapters: value.chapters.map { Chapter(title: $0.title, summary: $0.summary, startMs: Int($0.startMs)) },
            updatedAt: Date(unixMs: value.updatedAt))
    }
}

extension MeetingMatches {
    init(_ value: Bindings.MeetingMatches) {
        self.init(
            chapters: value.chapters.map {
                ChapterMatch(title: $0.title.map(TextRange.init), summary: $0.summary.map(TextRange.init))
            },
            turns: value.turns.map { $0.map(TextRange.init) })
    }
}
