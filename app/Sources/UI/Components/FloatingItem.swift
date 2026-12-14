import SwiftUI

/// What a floating action's menu offers: an entry that opens its corner panel, with the panel's bar title.
public struct FloatingItem<ID: Hashable>: Identifiable {
    public let id: ID
    let title: String
    let glyph: Glyph
    let barTitle: String

    /// `glyph`: its menu item's image (the app's mark for Ask).
    public init(_ id: ID, title: String, glyph: Glyph, barTitle: String) {
        self.id = id
        self.title = title
        self.glyph = glyph
        self.barTitle = barTitle
    }
}
