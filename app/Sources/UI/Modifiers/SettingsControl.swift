import SwiftUI

extension View {
    /// A menu or segmented control in a settings row: no label of its own, its natural width, neutral.
    public func settingsMenu() -> some View {
        labelsHidden().fixedSize().tint(Palette.primaryText)
    }

    /// A switch in a settings row: on in copper.
    public func settingsSwitch() -> some View {
        labelsHidden().toggleStyle(.switch).controlSize(.small).tint(Palette.accent)
    }
}
