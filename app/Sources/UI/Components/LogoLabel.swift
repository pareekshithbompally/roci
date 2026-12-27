import SwiftUI

/// A logo and its name on a control; the logo alone where the name has no room or stands elsewhere.
public struct LogoLabel: View {
    private let name: String
    private let logo: String?
    private let showsName: Bool

    /// Without a logo the name always shows.
    public init(_ name: String, logo: String?, showsName: Bool = true) {
        self.name = name
        self.logo = logo
        self.showsName = showsName || logo == nil
    }

    public var body: some View {
        HStack(spacing: Spacing.compact) {
            if let logo { LogoTile(logo, size: showsName ? IconSize.small : IconSize.medium) }
            if showsName { Text(name).lineLimit(1) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(name)
    }
}

#Preview("Logo label") {
    HStack(spacing: Spacing.large) {
        LogoLabel("GPT-4.1 mini", logo: "openai")
        LogoLabel("GPT-4.1 mini", logo: "openai", showsName: false)
        LogoLabel("Choose a Model", logo: nil, showsName: false)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
