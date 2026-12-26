import SwiftUI

/// Views that count as one place to click, though they lie apart: a box and the list that floats off it.
@MainActor public final class ClickArea {
    let views = NSHashTable<PlatformView>.weakObjects()

    public init() {}
}

extension View {
    /// Makes this view part of `area`.
    public func clickArea(_ area: ClickArea) -> some View {
        background { ClickAreaPart(area: area) }
    }

    /// While `isActive`, runs `action` on a click in this window outside `area`; the click still does what it does.
    public func onClick(outside area: ClickArea, isActive: Bool, perform action: @escaping @MainActor () -> Void)
        -> some View
    {
        background { if isActive { OutsideClicks(area: area, action: action) } }
    }
}
