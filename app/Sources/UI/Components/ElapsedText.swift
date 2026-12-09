import Foundation

/// How long something took, as the app writes it everywhere (a tool call, a reply, an average): "850ms", "1.2s", "1m 35s".
public enum ElapsedText {
    public static func format(milliseconds ms: Double) -> String {
        let elapsed = Duration.milliseconds(max(ms, 0))
        if ms < 1_000 { return elapsed.formatted(.units(allowed: [.milliseconds], width: .narrow)) }
        // Below a minute once rounded to a tenth: seconds with a tenth ("59.9s"); from there whole units ("1m 0s").
        if ms < 59_950 {
            return elapsed.formatted(.units(allowed: [.seconds], width: .narrow, fractionalPart: .show(length: 1)))
        }
        return elapsed.formatted(.units(allowed: [.hours, .minutes, .seconds], width: .narrow))
    }
}
