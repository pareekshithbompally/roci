import SwiftUI

/// A group of settings rows on one card, hairlines between rows, with an optional heading and footnote
/// (docs/design-system.md §5).
public struct SettingsSection<Content: View>: View {
    private let title: String?
    private let footer: String?
    private let content: Content

    public init(_ title: String? = nil, footer: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.footer = footer
        self.content = content()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            if let title {
                Text(title)
                    .font(Typography.section)
                    .foregroundStyle(Palette.primaryText)
                    .padding(.horizontal, Spacing.xSmall)
            }
            VStack(spacing: 0) {
                Group(subviews: content) { rows in
                    ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                        if index > 0 { Divider().overlay(Palette.hairline).padding(.leading, Spacing.medium) }
                        row
                    }
                }
            }
            .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
            .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.hairline))
            if let footer {
                Text(footer)
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .padding(.horizontal, Spacing.xSmall)
            }
        }
    }
}

#Preview("Settings section") {
    SettingsSection("A group", footer: "What the group does, in a line.") {
        SettingsRow("First")
        SettingsRow("Second")
        SettingsRow("Third")
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
