import SwiftUI

/// The app's colours, all semantic: they follow light and dark mode, the accent colour and Increase Contrast.
/// Never a literal colour in a view.
public enum Palette {
    public static let accent = Color.accentColor
    public static let primaryText = Color.primary
    public static let secondaryText = Color.secondary
    public static let tertiaryText = Color(nsColor: .tertiaryLabelColor)
    public static let separator = Color(nsColor: .separatorColor)
    public static let surface = Color(nsColor: .controlBackgroundColor)
    public static let window = Color(nsColor: .windowBackgroundColor)
    public static let fill = Color(nsColor: .quaternarySystemFill)
    public static let recording = Color(nsColor: .systemRed)
    public static let success = Color(nsColor: .systemGreen)
    public static let warning = Color(nsColor: .systemOrange)
    public static let failure = Color(nsColor: .systemRed)
    public static let info = Color(nsColor: .systemBlue)

    /// The colours the knowledge graph and legends give entity kinds, in order.
    public static let categories: [Color] = [
        Color(nsColor: .systemBlue), Color(nsColor: .systemPurple), Color(nsColor: .systemOrange),
        Color(nsColor: .systemTeal), Color(nsColor: .systemPink), Color(nsColor: .systemGreen),
        Color(nsColor: .systemYellow), Color(nsColor: .systemIndigo),
    ]
}
