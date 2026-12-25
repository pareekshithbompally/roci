import Bindings
import Client
import Foundation

extension Meeting {
    init(_ value: Bindings.MeetingRow) {
        self.init(
            id: value.id,
            title: value.title,
            inputSource: value.inputSource,
            phase: MeetingPhase(value.phase),
            calendarEventId: value.calendarEventId,
            participants: value.participants,
            createdAt: Date(unixMs: value.createdAt),
            updatedAt: Date(unixMs: value.updatedAt),
            categories: value.categories,
            recordingFilename: value.recordingFilename,
            audioRemovedAt: value.audioRemovedAt.map { Date(unixMs: $0) }
        )
    }
}
