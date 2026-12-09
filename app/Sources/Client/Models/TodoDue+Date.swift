import Foundation

extension TodoDue {
    /// The day (at its time, when it has one) on this Mac's calendar; nil for a day that doesn't exist.
    public var date: Date? {
        Calendar.current.date(
            from: DateComponents(year: year, month: month, day: day, hour: time?.hour, minute: time?.minute))
    }

    /// The due of `date`: its day, and its time of day when `hasTime`.
    public init(_ date: Date, hasTime: Bool) {
        let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: date)
        self.init(
            year: parts.year ?? 0, month: parts.month ?? 0, day: parts.day ?? 0,
            time: hasTime ? Time(hour: parts.hour ?? 0, minute: parts.minute ?? 0) : nil)
    }
}
