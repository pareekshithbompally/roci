import SwiftUI

/// Control and icon sizes (docs/design-system.md §4).
public enum Control {
    /// Heights of icon buttons, chips and rows.
    public static let xSmall: CGFloat = 24
    public static let small: CGFloat = 28
    public static let medium: CGFloat = 32
    public static let large: CGFloat = 36
    /// Settings rows.
    public static let settingsRow: CGFloat = 44
}

/// Icon edges (docs/design-system.md §4).
public enum IconSize {
    public static let xSmall: CGFloat = 14
    public static let small: CGFloat = 16
    /// The box an icon button's symbol is fitted into, whatever the symbol's own shape.
    public static let glyphBox: CGFloat = 15
    public static let medium: CGFloat = 20
    public static let large: CGFloat = 24
    public static let xLarge: CGFloat = 40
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
