import SwiftUI

/// What a model takes, gives and can do as grey SF Symbols: takes → gives · can, each named on hover; a guess dimmed.
public struct CapabilityIcons: View {
    /// One capability: its symbol, its name, and whether it rests on a guess.
    public struct Glyph: Hashable, Sendable {
        let systemImage: String
        let title: String
        let isGuessed: Bool

        public init(systemImage: String, title: String, isGuessed: Bool = false) {
            self.systemImage = systemImage
            self.title = title
            self.isGuessed = isGuessed
        }
    }

    private let takes: [Glyph]
    private let gives: [Glyph]
    private let can: [Glyph]

    public init(takes: [Glyph], gives: [Glyph], can: [Glyph]) {
        self.takes = takes
        self.gives = gives
        self.can = can
    }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            group(takes)
            if !takes.isEmpty, !gives.isEmpty { separator(Image(systemName: "arrow.right")) }
            group(gives)
            if !(takes.isEmpty && gives.isEmpty), !can.isEmpty { separator(Text(verbatim: "·")) }
            group(can)
        }
        .font(Typography.callout)
    }

    private func group(_ glyphs: [Glyph]) -> some View {
        ForEach(glyphs, id: \.self) { glyph in
            Image(systemName: glyph.systemImage)
                .foregroundStyle(glyph.isGuessed ? Palette.tertiaryText : Palette.secondaryText)
                .help(glyph.title)
                .accessibilityLabel(Text(glyph.title))
        }
    }

    private func separator(_ mark: some View) -> some View {
        mark.foregroundStyle(Palette.tertiaryText).accessibilityHidden(true)
    }
}

#Preview("Capability icons") {
    VStack(alignment: .leading, spacing: Spacing.medium) {
        CapabilityIcons(
            takes: [
                .init(systemImage: "text.alignleft", title: "Takes text"),
                .init(systemImage: "photo", title: "Takes image"),
            ],
            gives: [.init(systemImage: "text.alignleft", title: "Gives text")],
            can: [
                .init(systemImage: "wrench.and.screwdriver", title: "Tool calling"),
                .init(systemImage: "brain", title: "Thinking"),
            ])
        CapabilityIcons(
            takes: [.init(systemImage: "text.alignleft", title: "Takes text (estimated)", isGuessed: true)],
            gives: [.init(systemImage: "waveform", title: "Gives audio (estimated)", isGuessed: true)], can: [])
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
