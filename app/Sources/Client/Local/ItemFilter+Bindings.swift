import Bindings
import Foundation

extension ItemFilter {
    init(_ value: Bindings.ItemFilter) {
        self.init(
            kind: value.kind.map { ItemKind($0) },
            since: value.since.map { Int($0) },
            until: value.until.map { Int($0) },
            words: value.words,
            statuses: value.statuses,
            calendarEvent: value.calendarEvent
        )
    }

    var bindings: Bindings.ItemFilter {
        Bindings.ItemFilter(
            kind: kind.map { $0.bindings },
            since: since.map { Int64($0) },
            until: until.map { Int64($0) },
            words: words,
            statuses: statuses,
            calendarEvent: calendarEvent
        )
    }
}
