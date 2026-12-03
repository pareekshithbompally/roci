import Bindings
import Foundation

extension RecordInput {
    init(_ value: Bindings.RecordInput) {
        self.init(
            source: CaptureSource(value.source),
            title: value.title,
            calendarEventId: value.calendarEventId,
            calendarMeta: value.calendarMeta
        )
    }

    var bindings: Bindings.RecordInput {
        Bindings.RecordInput(
            source: source.bindings,
            title: title,
            calendarEventId: calendarEventId,
            calendarMeta: calendarMeta
        )
    }
}
