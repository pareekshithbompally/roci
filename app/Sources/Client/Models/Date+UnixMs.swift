import Foundation

extension Date {
    /// A time the backend sends as Unix milliseconds.
    public init(unixMs: Int64) {
        self.init(timeIntervalSince1970: TimeInterval(unixMs) / 1000)
    }

    /// This time as the Unix milliseconds the backend takes.
    public var unixMs: Int64 {
        Int64((timeIntervalSince1970 * 1000).rounded())
    }
}
