import SwiftUI

/// What the iPhone's taps feel like; a context menu brings the system's own.
public enum Haptic {
    /// A question leaves.
    public static let sent = SensoryFeedback.impact(weight: .light)
    /// A reply is all there.
    public static let finished = SensoryFeedback.impact(flexibility: .soft)
    public static let copied = SensoryFeedback.success
    /// A sheet opens from a tap.
    public static let opened = SensoryFeedback.selection
    /// A list pulled far enough to refresh.
    public static let caught = SensoryFeedback.impact(weight: .medium)
}

extension View {
    /// Plays `feedback` on the iPhone when `trigger` changes and `condition` agrees; the Mac plays none.
    public func haptic<Trigger: Equatable>(
        _ feedback: SensoryFeedback, trigger: Trigger,
        condition: @escaping (_ was: Trigger, _ now: Trigger) -> Bool = { _, _ in true }
    ) -> some View {
        #if os(iOS)
            sensoryFeedback(feedback, trigger: trigger, condition: condition)
        #else
            self
        #endif
    }
}
