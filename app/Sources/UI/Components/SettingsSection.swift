import SwiftUI

/// A group of settings rows on one card, hairlines between rows.
public struct SettingsSection<Content: View>: View {
    private let title: String?
    private let footer: String?
    private let failure: String?
    private let isLong: Bool
    private let content: Content

    /// `isLong`: hundreds of rows, each drawn only as it scrolls into view.
    public init(
        _ title: String? = nil, footer: String? = nil, failure: String? = nil, isLong: Bool = false,
        @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.footer = footer
        self.failure = failure
        self.isLong = isLong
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
                    Group {
                        if isLong {
                            LazyVStack(spacing: 0) { lined(rows) }
                        } else {
                            VStack(spacing: 0) { lined(rows) }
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

    /// The rows, a hairline between each two.
    private func lined(_ rows: SubviewsCollection) -> some View {
        ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
            VStack(spacing: 0) {
                if index > 0 { Divider().overlay(Palette.hairline).padding(.leading, Spacing.medium) }
                row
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
