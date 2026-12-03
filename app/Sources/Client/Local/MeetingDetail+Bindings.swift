import Bindings
import Foundation

extension MeetingDetail {
    init(_ value: Bindings.MeetingDetail) {
        self.init(
            id: value.id,
            title: value.title,
            inputSource: value.inputSource,
            status: MeetingStatus(value.status),
            calendarEventId: value.calendarEventId,
            calendarMeta: value.calendarMeta,
            createdAt: Date(unixMs: value.createdAt),
            updatedAt: Date(unixMs: value.updatedAt),
            categories: value.categories,
            audioRemovedAt: value.audioRemovedAt.map { Date(unixMs: $0) },
            transcript: value.transcript.map { Transcript($0) },
            summary: value.summary.map { MeetingSummary($0) },
            recordings: value.recordings.map(Recording.init),
            notes: value.notes.map(Note.init),
            todos: value.todos.map(Todo.init)
        )
    }
}
