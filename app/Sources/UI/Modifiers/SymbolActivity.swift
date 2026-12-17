import SwiftUI

/// What an SF Symbol does while its work runs (docs/design-system.md §7): nothing, a pulse, or variable colour.
public enum SymbolActivity: Sendable, Hashable {
    case none
    /// Work under way: recording, transcribing, summarizing, a live task.
    case pulse
    /// Listening: only for symbols with variable levels (the waveform).
    case variableColor
}

extension View {
    /// Plays `activity` on the symbols inside, with SF Symbols' own effects; held still under Reduce Motion.
    public func symbolActivity(_ activity: SymbolActivity) -> some View {
        modifier(SymbolActivityEffect(activity: activity))
    }
}

/// The one owner of symbol activity: the effect while it runs, none under Reduce Motion or while motion is held.
private struct SymbolActivityEffect: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld
    let activity: SymbolActivity

    func body(content: Content) -> some View {
        let moves = !reduceMotion && !motionHeld
        content
            .symbolEffect(.pulse, isActive: moves && activity == .pulse)
            .symbolEffect(.variableColor.iterative, isActive: moves && activity == .variableColor)
    }
}
