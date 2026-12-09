import Foundation

/// A recording's or a player's time as people read it: "4:31", or "1:04:31" past an hour.
public enum ClockText {
    public static func format(_ seconds: TimeInterval) -> String {
        let pattern: Duration.TimeFormatStyle.Pattern = seconds >= 3600 ? .hourMinuteSecond : .minuteSecond
        return Duration.seconds(Int(max(seconds, 0).rounded(.down))).formatted(.time(pattern: pattern))
    }
}
