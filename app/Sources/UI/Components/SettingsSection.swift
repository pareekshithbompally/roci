import SwiftUI

/// A group of settings rows on one card, hairlines between rows, with an optional heading, footnote and the failure of
/// its last action, shown under the card (docs/design-system.md §5).
public struct SettingsSection<Content: View>: View {
    private let title: String?
    private let footer: String?
    private let failure: String?
    private let content: Content

    public init(
        _ title: String? = nil, footer: String? = nil, failure: String? = nil, @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.footer = footer
        self.failure = failure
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
            // No rows, no card: an empty outline reads as broken.
            Group(subviews: content) { rows in
                if !rows.isEmpty {
                    VStack(spacing: 0) {
                        ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                            if index > 0 { Divider().overlay(Palette.hairline).padding(.leading, Spacing.medium) }
                            row
                        }
                    }
                    .background(Palette.raised)
                    .clipShape(.rect(cornerRadius: Radius.card))
                    .overlay(RoundedRectangle(cornerRadius: Radius.card).strokeBorder(Palette.hairline))
                }
            }
            if let failure { FailureNote(failure) }
            if let footer {
                // Footers wrap to their full height (never an ellipsis) and render their links ("[API Keys](…)").
                Text(Self.markdown(footer))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .tint(Palette.accent)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, Spacing.xSmall)
            }
        }
    }
}

extension SettingsSection {
    /// A footer's text with its inline markdown (links) rendered; plain text when it isn't markdown.
    static func markdown(_ text: String) -> AttributedString {
        (try? AttributedString(
            markdown: text, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)))
            ?? AttributedString(text)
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
