#if os(iOS)
    import SwiftUI

    /// An iPhone row led by a glyph: its title, a line under it, and what stands at its end, level with both.
    public struct GlyphRow<Accessory: View>: View {
        private let title: String
        private let detail: String?
        private let glyph: Glyph
        private let color: TileGround
        private let accessory: Accessory
        @Environment(\.dynamicTypeSize) private var typeSize

        /// `color`: its symbol's tile; a logo, the mark, a number or a ring has its own.
        public init(
            _ title: String, detail: String? = nil, glyph: Glyph, color: TileGround = .copper,
            @ViewBuilder accessory: () -> Accessory
        ) {
            self.title = title
            self.detail = detail
            self.glyph = glyph
            self.color = color
            self.accessory = accessory()
        }

        public var body: some View {
            layout {
                HStack(spacing: Spacing.medium) {
                    glyph.view(style: .color(color), tint: Palette.accent, size: IconSize.large)
                    words
                }
                accessory.foregroundStyle(Palette.secondaryText)
            }
        }

        private var words: some View {
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(title).font(Typography.body).foregroundStyle(Palette.primaryText)
                if let detail {
                    Text(detail).font(Typography.callout.monospacedDigit()).foregroundStyle(Palette.secondaryText)
                }
            }
            .multilineTextAlignment(.leading)
            .accessibilityElement(children: .combine)
            .frame(maxWidth: .infinity, alignment: .leading)
            .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
        }

        /// One line; at the accessibility text sizes what ends the row stands under it.
        private var layout: AnyLayout {
            typeSize.isAccessibilitySize
                ? AnyLayout(VStackLayout(alignment: .leading, spacing: Spacing.small))
                : AnyLayout(HStackLayout(spacing: Spacing.medium))
        }
    }

    extension GlyphRow where Accessory == EmptyView {
        public init(
            _ title: String, detail: String? = nil, glyph: Glyph, color: TileGround = .copper
        ) {
            self.init(title, detail: detail, glyph: glyph, color: color) { EmptyView() }
        }
    }

    #Preview("Glyph rows") {
        Form {
            GlyphRow("Studio Mac", detail: "Connected now", glyph: .connection(isConnected: true))
            GlyphRow("Home", detail: "Same Wi-Fi", glyph: .symbol("wifi"), color: .blue) { Text("Ready") }
            GlyphRow("Away", glyph: .logo("tailscale")) { Button("Set Up") {}.buttonStyle(.pill) }
            GlyphRow("Parakeet", detail: "292 of 731 MB", glyph: .progress(0.4)) {
                RoundButton(systemImage: "xmark", role: .quiet, help: "Cancel") {}
            }
            GlyphRow("Turn it on here", detail: "Sign in with the same account", glyph: .number(2))
        }
        .groupedCards()
        .tint(Palette.primaryText)
    }
#endif
