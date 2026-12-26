import CoreGraphics

/// Corner radii (docs/design-system.md §4).
public enum Radius {
    public static let keyCap: CGFloat = 4
    /// A logo tile's corners, as a share of its size.
    public static let tileCorner: CGFloat = 0.22
    /// Rows, chips, small controls.
    public static let small: CGFloat = 6
    /// Blocks inside content: code, tables, tool output.
    public static let block: CGFloat = 8
    /// Cards, popovers, the Mac's composer.
    public static let card: CGFloat = 12
    public static let sheet: CGFloat = 16
    public static let bubble: CGFloat = 18
    #if os(macOS)
        public static let composer = card
    #else
        /// Half the composer's one line, so at rest it is a capsule.
        public static let composer: CGFloat = 24
    #endif
    public static let medium = block
    public static let large = sheet
}
