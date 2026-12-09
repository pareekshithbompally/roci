import SwiftUI

/// What a model can do as a row of small grey SF Symbols, each named on hover; a guessed one is dimmed.
public struct FeatureIcons: View {
    /// One feature: its symbol, its name, and whether it rests on a guess.
    public struct Feature: Hashable, Sendable {
        let systemImage: String
        let title: String
        let isGuessed: Bool

        public init(systemImage: String, title: String, isGuessed: Bool = false) {
            self.systemImage = systemImage
            self.title = title
            self.isGuessed = isGuessed
        }
    }

    private let features: [Feature]

    public init(_ features: [Feature]) {
        self.features = features
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            ForEach(features, id: \.self) { feature in
                Image(systemName: feature.systemImage)
                    .foregroundStyle(feature.isGuessed ? Palette.tertiaryText : Palette.secondaryText)
                    .help(feature.title)
                    .accessibilityLabel(Text(feature.title))
            }
        }
        .font(Typography.callout)
    }
}

#Preview("Feature icons") {
    FeatureIcons([
        .init(systemImage: "eye", title: "Vision"), .init(systemImage: "wrench.and.screwdriver", title: "Tool calling"),
        .init(systemImage: "brain", title: "Thinking", isGuessed: true),
    ])
    .padding(Spacing.large)
    .background(Palette.page)
}
