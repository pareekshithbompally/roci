import Bindings
import Foundation

extension Meeting {
    init(_ value: Bindings.MeetingRow) {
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
            recordingFilename: value.recordingFilename,
            audioRemovedAt: value.audioRemovedAt.map { Date(unixMs: $0) }
        )
    }
}
