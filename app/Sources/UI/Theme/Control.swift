import SwiftUI

/// Control and icon sizes (docs/design-system.md §4); the ones that differ are in `Control+Mac` and `Control+Phone`.
public enum Control {
    /// Settings rows.
    public static let settingsRow: CGFloat = 44
    /// The clear edge an icon button keeps round its glyph box: a row trims its margin by it, so the icon lines up.
    public static let iconInset: CGFloat = (small - IconSize.glyphBox) / 2
}

/// Icon edges (docs/design-system.md §4).
public enum IconSize {
    /// A page's own badge, on its banner (`NameBadge`).
    public static let banner: CGFloat = 72
    /// A suggestion's drawing (`OfferCard`).
    public static let offer: CGFloat = 48
    /// The connection's mark in a row or on a page; only a line of text (`StatusLine`) has it smaller.
    public static let connection: CGFloat = 28
    /// The column every row's leading glyph sits in (sidebars, menus, settings rows), so titles line up.
    public static let rowGlyph: CGFloat = medium
    /// A symbol's share of its tile (`SymbolTile`).
    public static let tileSymbol: CGFloat = 0.55
}

/// The weights SF Symbols are drawn in, so icons share one stroke across the app.
public enum SymbolWeight {
    /// Line icons in rows, toolbars and empty states, as the old app drew them.
    public static let line = Font.Weight.light
    /// A glyph on a filled button, and a disclosure's chevron: heavy enough to read at its small size.
    public static let control = Font.Weight.semibold
    /// A symbol inside its tile (`SymbolTile`).
    public static let tile = Font.Weight.medium
}

/// How prominent an action is (docs/design-system.md §5): one primary per surface, never at a small size.
public enum ActionRole: Sendable {
    /// The surface's one forward action: filled (`Palette.mainAction`), so its ground shows on any tinted callout.
    case primary
    /// Any further action: bordered.
    case secondary
}

extension View {
    /// An action button drawn for its role, at the regular control size.
    public func action(_ role: ActionRole) -> some View {
        modifier(ActionStyle(role: role))
    }
}

extension View {
    /// The main action's colours, for a system button filled with its tint; on the Mac the system colours its words.
    func mainActionColors() -> some View {
        #if os(iOS)
            tint(Palette.mainAction).foregroundStyle(Palette.onMainAction)
        #else
            tint(Palette.mainAction)
        #endif
    }
}

private struct ActionStyle: ViewModifier {
    let role: ActionRole

    func body(content: Content) -> some View {
        switch role {
        case .primary: content.buttonStyle(.borderedProminent).mainActionColors().controlSize(.regular)
        case .secondary: content.buttonStyle(.bordered).controlSize(.regular)
        }
    }
}
