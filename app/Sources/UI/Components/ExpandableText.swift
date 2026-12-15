import SwiftUI

/// Long text shown to `lines` lines with Show more ⌄, unfolded in place and folded back with Show less ⌃ (Messages' way).
public struct ExpandableText: View {
    private let text: String
    private let lines: Int
    @State private var isExpanded = false
    /// The fold hides some of it, for VoiceOver and clicks; the layout decides for itself what shows.
    @State private var isFolding = false

    public init(_ text: String, lines: Int = Layout.collapsedLines) {
        self.text = text
        self.lines = lines
    }

    public var body: some View {
        FoldLayout(isExpanded: isExpanded, spacing: Spacing.compact) {
            Text(text).lineLimit(isExpanded ? nil : lines)
            // The whole text, unseen, to learn whether the clamp hides any of it.
            Text(text).hidden()
            toggle
                .frame(minHeight: .zero, maxHeight: .infinity, alignment: .top)
                .clipped()
                .onGeometryChange(for: Bool.self) {
                    $0.size.height > 0
                } action: {
                    isFolding = $0
                }
                .allowsHitTesting(isFolding)
                .accessibilityHidden(!isFolding)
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

/// The shown text, the whole text (only measured) and the toggle under it, which has no height while nothing is hidden:
/// settled in one pass, so the toggle never arrives after the text.
private struct FoldLayout: SwiftUI.Layout {
    let isExpanded: Bool
    let spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let (text, toggle) = sizes(subviews, width: proposal.width)
        return CGSize(
            width: max(text.width, toggle.width),
            height: text.height + (toggle.height > 0 ? spacing + toggle.height : 0))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (text, toggle) = sizes(subviews, width: bounds.width)
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: text.height))
        subviews[1].place(at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: nil))
        subviews[2].place(
            at: CGPoint(x: bounds.minX, y: bounds.minY + text.height + (toggle.height > 0 ? spacing : 0)),
            proposal: ProposedViewSize(toggle))
    }

    /// The shown text's size and the toggle's: none while the whole text shows folded.
    private func sizes(_ subviews: Subviews, width: CGFloat?) -> (text: CGSize, toggle: CGSize) {
        let proposal = ProposedViewSize(width: width, height: nil)
        let text = subviews[0].sizeThatFits(proposal)
        let folds = isExpanded || subviews[1].sizeThatFits(proposal).height > text.height + 1
        return (text, folds ? subviews[2].sizeThatFits(.unspecified) : .zero)
    }
}

#Preview("Expandable text") {
    ExpandableText(String(repeating: "A long sent message that runs on for many lines to show the fold. ", count: 14))
        .font(Typography.prose)
        .padding(Spacing.large)
        .frame(width: Layout.chatColumn * Layout.bubbleMaxShare)
        .background(Palette.page)
}
