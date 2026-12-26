import Bindings
import Client
import Foundation

extension RecordInput {
    init(_ value: Bindings.RecordInput) {
        self.init(
            source: value.source.map(CaptureSource.init), title: value.title,
            calendarEvent: value.calendarEvent.map(CalendarEvent.init))
    }

    var bindings: Bindings.RecordInput {
        Bindings.RecordInput(source: source?.bindings, title: title, calendarEvent: calendarEvent?.bindings)
    }
}
