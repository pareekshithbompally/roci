import SwiftUI

/// A settings pane's header, as macOS System Settings leads a pane: its art, its name and a line on what it covers, on a
/// card above its rows; About adds a caption (the version) and a footer (a link, the copyright)
/// (docs/design-system.md §5).
public struct PaneHeader: View {
    /// A link under the header.
    public struct HeaderLink: Sendable {
        public let title: String
        public let url: URL
        /// A mark drawn before the title in the link's colour (the site it opens, e.g. GitHub).
        public let icon: Image?

        public init(_ title: String, url: URL, icon: Image? = nil) {
            self.title = title
            self.url = url
            self.icon = icon
        }
    }

    private let art: Image
    private let title: String
    private let description: String
    private let caption: String?
    private let link: HeaderLink?
    private let footnote: String?

    public init(
        art: Image, title: String, description: String, caption: String? = nil, link: HeaderLink? = nil,
        footnote: String? = nil
    ) {
        self.art = art
        self.title = title
        self.description = description
        self.caption = caption
        self.link = link
        self.footnote = footnote
    }

    public var body: some View {
        VStack(spacing: Spacing.small) {
            Glyph.art(art).view(style: .tile, tint: .clear, size: Layout.paneArt).padding(.bottom, Spacing.xSmall)
            Text(title).font(Typography.title1)
            Text(description)
                .font(Typography.body)
                .foregroundStyle(Palette.secondaryText)
                .multilineTextAlignment(.center)
            if let caption {
                Text(caption).font(Typography.callout).foregroundStyle(Palette.tertiaryText)
            }
            if link != nil || footnote != nil {
                VStack(spacing: Spacing.xSmall) {
                    if let link {
                        Link(destination: link.url) {
                            Label {
                                Text(link.title)
                            } icon: {
                                link.icon?.renderingMode(.template).resizable().scaledToFit()
                                    .frame(width: IconSize.xSmall, height: IconSize.xSmall)
                            }
                        }
                        .font(Typography.callout)
                    }
                    if let footnote {
                        Text(footnote).font(Typography.caption).foregroundStyle(Palette.tertiaryText)
                    }
                }
                .padding(.top, Spacing.small)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(Spacing.xLarge)
        .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
        .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.hairline))
    }
}

#Preview("Pane header: about") {
    let link = PaneHeader.HeaderLink("App on GitHub", url: URL(filePath: "/"), icon: Art.mark("github"))
    PaneHeader(
        art: Art.pane("about"), title: "App", description: "What the app is, in a line.", caption: "Version 2.0.0",
        link: link, footnote: "Copyright © 2026 Its Author"
    )
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}

#Preview("Pane header") {
    PaneHeader(art: Art.pane("general"), title: "General", description: "How the app records, imports and looks.")
        .frame(width: Layout.settingsColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}
