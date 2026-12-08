import SwiftUI

/// A model as a badge, as the old app drew it (`ModelBadge`): its logo tile and readable name on a neutral pill washed in
/// the logo's own colour (a mono logo keeps the plain pill), its provider on hover. Every view that names a model that did
/// some work shows it this way.
public struct ModelBadge: View {
    private let logo: String
    private let title: String
    private let provider: String
    @Environment(\.colorScheme) private var scheme

    /// `logo`: the tile's name (`Art.logo`); `title`: the model's readable name; `provider`: its provider's name.
    public init(logo: String, title: String, provider: String) {
        self.logo = logo
        self.title = title
        self.provider = provider
    }

    public var body: some View {
        let tint = LogoTint.of(logo: logo)
        HStack(spacing: Spacing.xSmall) {
            LogoTile(logo, size: IconSize.xSmall)
            Text(title).lineLimit(1).truncationMode(.tail)
        }
        .font(Typography.badge)
        .foregroundStyle(tint == nil ? Palette.secondaryText : Palette.primaryText)
        .padding(.horizontal, Spacing.small)
        .padding(.vertical, Spacing.hairline)
        .background {
            Capsule().fill(Palette.layer2).overlay {
                if let tint {
                    Capsule().fill(
                        LogoTint.wash(tint, from: LogoTint.badgeFrom, to: LogoTint.badgeTo, dark: scheme == .dark))
                }
            }
        }
        .help(provider)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(title))
        .accessibilityHint(Text(provider))
    }
}

#Preview("Model badges", traits: .sizeThatFitsLayout) {
    VStack(alignment: .leading, spacing: Spacing.small) {
        ModelBadge(logo: "nvidia", title: "Parakeet", provider: "On this device")
        ModelBadge(logo: "openai", title: "GPT-5", provider: "OpenAI")
        ModelBadge(logo: "ai", title: "whisper-large-v3", provider: "On this device")
    }
    .padding(Spacing.medium)
}
