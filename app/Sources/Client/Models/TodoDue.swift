import Foundation

/// When a to-do is due: its day, and its local time when one was set (Rust's one due form).
public struct TodoDue: Sendable, Hashable {
    /// A due date's time of day, local.
    public struct Time: Sendable, Hashable {
        public var hour: Int
        public var minute: Int

        public init(hour: Int, minute: Int) {
            self.hour = hour
            self.minute = minute
        }
    }

    public var year: Int
    public var month: Int
    public var day: Int
    public var time: Time?

    public init(year: Int, month: Int, day: Int, time: Time? = nil) {
        self.year = year
        self.month = month
        self.day = day
        self.time = time
    }
}
