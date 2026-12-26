import SwiftUI

extension View {
    /// What of a small control answers a press: its `shape` on the Mac; on the iPhone a finger's size round it.
    func touchTarget(_ shape: some InsettableShape = .rect) -> some View {
        #if os(macOS)
            contentShape(shape)
        #else
            contentShape(shape.inset(by: (Control.small - Control.touch) / 2))
        #endif
    }

    /// A small action over content: there on the Mac while the pointer is over it; always there for a finger.
    func shownOnHover(_ isHovered: Bool) -> some View {
        #if os(macOS)
            opacity(isHovered ? 1 : 0).allowsHitTesting(isHovered)
        #else
            self
        #endif
    }
}
