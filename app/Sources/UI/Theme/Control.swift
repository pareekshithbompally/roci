import CoreGraphics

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
    public static let medium: CGFloat = 20
    public static let large: CGFloat = 24
    public static let xLarge: CGFloat = 40
}
