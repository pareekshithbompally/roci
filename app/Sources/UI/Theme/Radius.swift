import CoreGraphics

/// Corner radii, matched to macOS 26's concentric shapes.
public enum Radius {
    public static let small: CGFloat = 6
    public static let keyCap: CGFloat = 4
    public static let medium: CGFloat = 10
    public static let large: CGFloat = 16
    public static let card: CGFloat = 20
    /// A chat message's bubble.
    public static let bubble: CGFloat = 18
    /// The composer's card.
    public static let composer: CGFloat = 22
}
