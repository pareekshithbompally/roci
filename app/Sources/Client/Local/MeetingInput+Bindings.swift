import Bindings
import Foundation

extension MeetingInput {
    init(_ value: Bindings.MeetingUpsertInput) {
        self.init(
            id: value.id,
            title: value.title,
            inputSource: value.inputSource,
            calendarEventId: value.calendarEventId,
            categories: value.categories,
            createdAt: value.createdAt.map { Date(unixMs: $0) }
        )
    }

    var bindings: Bindings.MeetingUpsertInput {
        Bindings.MeetingUpsertInput(
            id: id,
            title: title,
            inputSource: inputSource,
            calendarEventId: calendarEventId,
            categories: categories,
            createdAt: createdAt.map { $0.unixMs }
        )
    }
}
