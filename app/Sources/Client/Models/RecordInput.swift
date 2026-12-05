import Foundation

public struct RecordInput: Sendable, Hashable {
    /// nil: Settings › General's capture source.
    public var source: CaptureSource?
    public var title: String
    public var calendarEventId: String?
    public var calendarMeta: String?

    public init(
        source: CaptureSource? = nil,
        title: String,
        calendarEventId: String? = nil,
        calendarMeta: String? = nil
    ) {
        self.source = source
        self.title = title
        self.calendarEventId = calendarEventId
        self.calendarMeta = calendarMeta
    }
}
