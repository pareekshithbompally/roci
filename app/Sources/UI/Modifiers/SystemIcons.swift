import SwiftUI

extension View {
    /// Leaves the icons of a toolbar's or a menu's items to macOS: the text's colour, white on the highlighted row.
    /// Put it on the items (a button, a toggle, a menu, or a group of them), never on a label, where a menu ignores it.
    public func systemIcons() -> some View {
        tint(nil)
    }
}
