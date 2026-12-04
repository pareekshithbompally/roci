import SwiftUI

/// Plain paragraphs in a settings page, under an optional heading and on no card: legal text, a licence
/// (docs/design-system.md §5). `monospaced` keeps a licence's own line breaks and spacing.
public struct SettingsProse: View {
    private let title: String?
    private let paragraphs: [String]
    private let monospaced: Bool

    public init(_ title: String? = nil, paragraphs: [String], monospaced: Bool = false) {
        self.title = title
        self.paragraphs = paragraphs
        self.monospaced = monospaced
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            if let title {
                Text(title).font(Typography.section).foregroundStyle(Palette.primaryText)
            }
            ForEach(Array(paragraphs.enumerated()), id: \.offset) { _, paragraph in
                Text(paragraph)
                    .font(monospaced ? Typography.monospaced : Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, Spacing.xSmall)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

#Preview("Settings prose") {
    SettingsProse("Trademarks", paragraphs: ["The first paragraph of a notice.", "A second paragraph after it."])
        .frame(width: Layout.settingsColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}
