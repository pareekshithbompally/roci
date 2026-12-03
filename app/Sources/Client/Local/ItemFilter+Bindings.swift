import Bindings
import Foundation

extension ItemFilter {
    init(_ value: Bindings.ItemFilter) {
        self.init(
            kind: value.kind.map { ItemKind($0) },
            since: value.since.map { Date(unixMs: $0) },
            until: value.until.map { Date(unixMs: $0) },
            words: value.words,
            statuses: value.statuses,
            calendarEvent: value.calendarEvent
        )
    }

    var bindings: Bindings.ItemFilter {
        Bindings.ItemFilter(
            kind: kind.map { $0.bindings },
            since: since.map(\.unixMs),
            until: until.map(\.unixMs),
            words: words,
            statuses: statuses,
            calendarEvent: calendarEvent
        )
    }
}
