#if os(iOS)
    import SwiftUI

    /// What a bottom sheet's list is about, as its first section's header: a glyph, a headline and a line, centred.
    public struct SheetHeader: View {
        private let title: String
        private let detail: String
        private let glyph: Glyph

        public init(_ title: String, detail: String, glyph: Glyph) {
            self.title = title
            self.detail = detail
            self.glyph = glyph
        }

        public var body: some View {
            VStack(spacing: Spacing.small) {
                glyph.view(style: .tile, tint: Palette.primaryText, size: IconSize.xLarge)
                Text(title).font(Typography.title3).foregroundStyle(Palette.primaryText)
                    .accessibilityAddTraits(.isHeader)
                Text(detail).font(Typography.callout).foregroundStyle(Palette.secondaryText)
            }
            .multilineTextAlignment(.center)
            .frame(maxWidth: .infinity)
            .textCase(nil)
            .padding(.bottom, Spacing.medium)
        }
    }

    #Preview("Sheet header") {
        List {
            Section {
                GlyphRow("The first step", glyph: .step(.done))
            } header: {
                SheetHeader("Use it anywhere", detail: "One line about how.", glyph: .logo("tailscale"))
            }
        }
        .groupedCards()
    }
#endif
