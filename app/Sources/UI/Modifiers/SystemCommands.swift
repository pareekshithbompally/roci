import SwiftUI

extension View {
    /// Runs `action` on Esc: the Mac's cancel command, or the key itself on a keyboard joined to an iPhone.
    func onEscape(perform action: @escaping () -> Void) -> some View {
        #if os(macOS)
            onExitCommand(perform: action)
        #else
            onKeyPress(.escape) {
                action()
                return .handled
            }
        #endif
    }

    /// What ⌘C copies here, the Edit menu's Copy; the iPhone has no such command, and copies from a row's own menu.
    public func onCopy(perform items: @escaping () -> [NSItemProvider]) -> some View {
        #if os(macOS)
            onCopyCommand(perform: items)
        #else
            self
        #endif
    }

    /// The arrow over everything here but its text; a finger has no pointer.
    public func arrowPointer() -> some View {
        #if os(macOS)
            pointerStyle(.default)
        #else
            self
        #endif
    }
}
