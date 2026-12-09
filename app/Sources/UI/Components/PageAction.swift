import SwiftUI

/// A screen's action, for its floating button (`FloatingAction`) or a notice: its words, an optional glyph (an SF Symbol
/// or the app's mark, for Ask), and what it does.
public struct PageAction: Identifiable {
    public let title: String
    public let glyph: Glyph?
    public let action: () -> Void

    public init(_ title: String, glyph: Glyph? = nil, action: @escaping () -> Void) {
        self.title = title
        self.glyph = glyph
        self.action = action
    }

    /// An action led by an SF Symbol.
    public init(_ title: String, systemImage: String, action: @escaping () -> Void) {
        self.init(title, glyph: .symbol(systemImage), action: action)
    }

    public var id: String { title }
}
