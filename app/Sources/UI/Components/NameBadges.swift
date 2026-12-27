import SwiftUI

/// Who is in something: the first few people's initials, then how many more.
struct NameBadges: View {
    private let names: [String]
    private let more: Int
    private let isOnBanner: Bool
    private let tint: Color?
    private let label: String

    /// `more`: people beyond `names` that only a count is known of.
    init(_ names: [String], limit: Int, more: Int = 0, isOnBanner: Bool = false, tint: Color? = nil) {
        self.names = Array(names.prefix(limit))
        self.more = max(names.count - limit, 0) + more
        self.isOnBanner = isOnBanner
        self.tint = tint
        label = names.formatted(.list(type: .and))
    }

    var body: some View {
        HStack(spacing: Spacing.xSmall) {
            ForEach(Array(names.enumerated()), id: \.offset) { _, name in
                NameBadge(.person(name), size: .row, isOnBanner: isOnBanner, tint: tint).help(name)
            }
            if more > 0 {
                Text(verbatim: "+\(more)")
                    .font(Typography.figure)
                    .foregroundStyle(isOnBanner ? Palette.bannerText : tint ?? Palette.secondaryText)
            }
        }
        .accessibilityElement()
        .accessibilityLabel(label)
    }
}

#Preview("Name badges in a row", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        NameBadges(["Asha Rao", "Sam Rivera", "Ade Okafor"], limit: Layout.offerFaces)
        NameBadges(["Asha Rao"], limit: Layout.offerFaces, more: 2, tint: Palette.offerMeeting)
    }
    .padding(Layout.sectionGap)
    .background(Palette.page)
}
