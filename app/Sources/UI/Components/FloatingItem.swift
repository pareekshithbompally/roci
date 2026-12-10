import SwiftUI

/// What a floating action's menu offers: an entry that opens its corner panel, with the panel's bar title.
public struct FloatingItem<ID: Hashable>: Identifiable {
    public let id: ID
    let title: String
    let glyph: Glyph
    let barTitle: String
    /// A button in its panel's bar, before ⌄ (Ask's New Chat).
    let barAction: PanelBarAction?

    /// `glyph`: its menu item's image (the app's mark for Ask).
    public init(_ id: ID, title: String, glyph: Glyph, barTitle: String, barAction: PanelBarAction? = nil) {
        self.id = id
        self.title = title
        self.glyph = glyph
        self.barTitle = barTitle
        self.barAction = barAction
    }
}

/// A corner panel's own button, by its symbol and tooltip.
public struct PanelBarAction {
    let systemImage: String
    let help: String
    let action: () -> Void

    public init(_ systemImage: String, help: String, action: @escaping () -> Void) {
        self.systemImage = systemImage
        self.help = help
        self.action = action
    }
}
