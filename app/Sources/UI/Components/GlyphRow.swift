#if os(iOS)
    import SwiftUI

    /// An iPhone row led by a glyph: its title, a line under it, and what stands at its end, level with both.
    public struct GlyphRow<Accessory: View>: View {
        private let title: String
        private let detail: String?
        private let glyph: Glyph
        private let style: Glyph.Style
        private let tint: Color
        private let accessory: Accessory
        @Environment(\.dynamicTypeSize) private var typeSize

        /// `style` and `tint`: how its glyph is drawn, a tile in the text's colour unless the row is about something live.
        public init(
            _ title: String, detail: String? = nil, glyph: Glyph, style: Glyph.Style = .tile,
            tint: Color = Palette.primaryText, @ViewBuilder accessory: () -> Accessory
        ) {
            self.title = title
            self.detail = detail
            self.glyph = glyph
            self.style = style
            self.tint = tint
            self.accessory = accessory()
        }

        public var body: some View {
            layout {
                HStack(spacing: Spacing.medium) {
                    glyph.view(style: style, tint: tint, size: IconSize.large)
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
            _ title: String, detail: String? = nil, glyph: Glyph, style: Glyph.Style = .tile,
            tint: Color = Palette.primaryText
        ) {
            self.init(title, detail: detail, glyph: glyph, style: style, tint: tint) { EmptyView() }
        }
    }

    #Preview("Glyph rows") {
        Form {
            GlyphRow("Studio Mac", detail: "Connected now", glyph: .connection(isConnected: true))
            GlyphRow("Home", detail: "Same Wi-Fi", glyph: .symbol("wifi")) { Text("Ready") }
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
