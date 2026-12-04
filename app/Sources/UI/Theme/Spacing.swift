import CoreGraphics

/// The 4-point spacing scale (docs/design-system.md §4): every padding and gap is one of these.
public enum Spacing {
    public static let pixel: CGFloat = 1
    public static let hairline: CGFloat = 2
    public static let xSmall: CGFloat = 4
    public static let compact: CGFloat = 6
    public static let small: CGFloat = 8
    public static let snug: CGFloat = 10
    public static let medium: CGFloat = 12
    public static let large: CGFloat = 16
    public static let roomy: CGFloat = 20
    public static let xLarge: CGFloat = 24
    public static let xxLarge: CGFloat = 32
}
