#if os(iOS)
    import SwiftUI

    /// An iPhone settings row led by a glyph: its title, a line under it, and what stands at its end.
    public struct GlyphRow<Accessory: View>: View {
        private let title: String
        private let detail: String?
        private let glyph: Glyph
        private let accessory: Accessory

        public init(
            _ title: String, detail: String? = nil, glyph: Glyph, @ViewBuilder accessory: () -> Accessory
        ) {
            self.title = title
            self.detail = detail
            self.glyph = glyph
            self.accessory = accessory()
        }

        public var body: some View {
            LabeledContent {
                accessory
            } label: {
                HStack(spacing: Spacing.medium) {
                    glyph.view(style: .tile, tint: Palette.primaryText, size: IconSize.large)
                    VStack(alignment: .leading, spacing: Spacing.hairline) {
                        Text(title).font(Typography.body).foregroundStyle(Palette.primaryText)
                        if let detail {
                            Text(detail).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                        }
                    }
                }
            }
        }
    }

    extension GlyphRow where Accessory == EmptyView {
        public init(_ title: String, detail: String? = nil, glyph: Glyph) {
            self.init(title, detail: detail, glyph: glyph) { EmptyView() }
        }
    }

    #Preview("Glyph rows") {
        Form {
            GlyphRow("Studio Mac", detail: "Connected now", glyph: .connection(isConnected: true))
            GlyphRow("Home", detail: "Same Wi-Fi", glyph: .symbol("wifi")) { Text("Ready") }
            GlyphRow("Away", glyph: .logo("tailscale")) { Button("Set Up…") {} }
        }
        .tint(Palette.primaryText)
    }
#endif
