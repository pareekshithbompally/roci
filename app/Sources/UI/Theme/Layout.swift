import CoreGraphics

/// The app's fixed sizes. Views take every width, height and offset from here.
public enum Layout {
    /// The reading column of chats and meetings.
    public static let chatColumn: CGFloat = 768
    public static let sidebarMin: CGFloat = 220
    public static let sidebarIdeal: CGFloat = 260
    public static let sidebarMax: CGFloat = 360
    /// The composer's text area grows up to this many lines.
    public static let composerMaxLines = 10
    public static let composerControl: CGFloat = 30
    /// The composer's text area is at least this tall, so it reads as a place to write.
    public static let composerMinText: CGFloat = 44
    public static let menuMinWidth: CGFloat = 240
    public static let menuMaxWidth: CGFloat = 340
    public static let menuMaxHeight: CGFloat = 420
    public static let menuIcon: CGFloat = 18
    /// The ⌘K palette.
    public static let paletteWidth: CGFloat = 576
    public static let paletteHeight: CGFloat = 420
    public static let iconColumn: CGFloat = 16
    public static let markSmall: CGFloat = 20
    public static let markLarge: CGFloat = 44
    /// The landing glow's square and blur.
    public static let glowSize: CGFloat = 352
    public static let glowBlur: CGFloat = 56
    /// A user message leaves at least this much of the column empty beside it.
    public static let bubbleInset: CGFloat = 80
    public static let toolOutputMaxHeight: CGFloat = 200
    public static let chartHeight: CGFloat = 220
}
