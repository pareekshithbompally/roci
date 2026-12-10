import SwiftUI

/// Long text shown to `lines` lines with Show more ⌄, unfolded in place and folded back with Show less ⌃ (Messages' way).
public struct ExpandableText: View {
    private let text: String
    private let lines: Int
    @State private var isExpanded = false
    @State private var fullHeight: CGFloat = 0
    @State private var shownHeight: CGFloat = 0

    public init(_ text: String, lines: Int = Layout.collapsedLines) {
        self.text = text
        self.lines = lines
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.compact) {
            Text(text)
                .lineLimit(isExpanded ? nil : lines)
                .background(alignment: .top) {
                    // The whole text at the same width, unseen, to learn whether the clamp hides any of it.
                    Text(text)
                        .fixedSize(horizontal: false, vertical: true)
                        .hidden()
                        .onGeometryChange(for: CGFloat.self) {
                            $0.size.height
                        } action: {
                            fullHeight = $0
                        }
                }
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.height
                } action: {
                    shownHeight = $0
                }
            if isExpanded || fullHeight > shownHeight + 1 { toggle }
        }
        .motion(Motion.standard, value: isExpanded)
    }

    private var toggle: some View {
        Button {
            isExpanded.toggle()
        } label: {
            HStack(spacing: Spacing.compact) {
                Text(isExpanded ? String(localized: "Show less") : String(localized: "Show more"))
                Image(systemName: isExpanded ? "chevron.up" : "chevron.down")
            }
            .font(Typography.callout)
            .foregroundStyle(Palette.secondaryText)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}

#Preview("Expandable text") {
    ExpandableText(String(repeating: "A long sent message that runs on for many lines to show the fold. ", count: 14))
        .font(Typography.prose)
        .padding(Spacing.large)
        .frame(width: Layout.chatColumn * Layout.bubbleMaxShare)
        .background(Palette.page)
}
