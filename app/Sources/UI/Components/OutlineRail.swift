import SwiftUI

/// A page's headings as short ticks at its edge, the current one strong; hovered, a glass panel lists them to jump to.
public struct OutlineRail: View {
    private let outline: Outline
    private let current: Outline.Heading.ID?
    private let onSelect: (Outline.Heading.ID) -> Void
    @State private var isOpen = false

    public init(_ outline: Outline, current: Outline.Heading.ID?, onSelect: @escaping (Outline.Heading.ID) -> Void) {
        self.init(outline, current: current, isOpen: false, onSelect: onSelect)
    }

    /// `isOpen`: the panel showing from the start (previews).
    init(
        _ outline: Outline, current: Outline.Heading.ID?, isOpen: Bool,
        onSelect: @escaping (Outline.Heading.ID) -> Void
    ) {
        self.outline = outline
        self.current = current
        self.onSelect = onSelect
        _isOpen = State(initialValue: isOpen)
    }

    public var body: some View {
        // The panel grows out of the ticks at the edge and folds back into them, on the app's panel motion.
        ZStack(alignment: .leading) {
            ticks
                .scaleEffect(isOpen ? Motion.panelScale : 1, anchor: .leading)
                .opacity(isOpen ? 0 : 1)
            if isOpen {
                panel.transition(.scale(scale: Motion.panelScale, anchor: .leading).combined(with: .opacity))
            }
        }
        .onHover { isOpen = $0 }
        .motion(Motion.standard, value: isOpen)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Outline"))
        .accessibilityActions {
            ForEach(outline.headings) { heading in
                Button(heading.title) { onSelect(heading.id) }
            }
        }
    }

    /// The outline's top level, so every outline starts flush whatever its first heading's level.
    private var top: Int { outline.headings.map(\.level).min() ?? 1 }

    /// How far `heading` sits under the top level, at most two steps.
    private func depth(_ heading: Outline.Heading) -> CGFloat { CGFloat(min(max(heading.level - top, 0), 2)) }

    /// One tick per heading, closer together when a long outline would outgrow the panel's height.
    private var ticks: some View {
        let count = CGFloat(outline.headings.count)
        let room = Layout.outlinePanelMaxHeight - count * Layout.outlineTickHeight
        let gap = count > 1 ? min(Layout.outlineTickGap, max(room / (count - 1), Spacing.pixel)) : 0
        return VStack(alignment: .leading, spacing: gap) {
            ForEach(outline.headings) { heading in
                Capsule()
                    .fill(heading.id == current ? Palette.primaryText : Palette.tertiaryText)
                    .frame(
                        width: Layout.outlineTickWidth - depth(heading) * Layout.outlineTickStep,
                        height: Layout.outlineTickHeight)
            }
        }
        .padding(Spacing.small)
        .contentShape(.rect)
    }

    /// As tall as its headings, up to the cap, then scrolling within it.
    private var panel: some View {
        ScrollView { rows }
            .scrollIndicators(.never)
            .scrollBounceBehavior(.basedOnSize)
            .frame(width: Layout.outlinePanelWidth)
            .frame(maxHeight: Layout.outlinePanelMaxHeight)
            .fixedSize(horizontal: false, vertical: true)
            .glassEffect(.regular, in: .rect(cornerRadius: Radius.card))
    }

    private var rows: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(outline.headings) { heading in
                OutlineRow(
                    title: heading.title, indent: depth(heading) * Spacing.medium, isCurrent: heading.id == current
                ) { onSelect(heading.id) }
            }
        }
        .padding(Spacing.small)
    }
}

/// A heading in the outline panel: its title at its level's indent, the current one marked by a bar, lit on hover.
private struct OutlineRow: View {
    let title: String
    let indent: CGFloat
    let isCurrent: Bool
    let action: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: action) {
            Text(title)
                .font(Typography.body)
                .foregroundStyle(isCurrent ? Palette.primaryText : Palette.secondaryText)
                .lineLimit(1)
                .padding(.leading, indent)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Spacing.small)
                .padding(.vertical, Spacing.compact)
                .background(isHovered ? Palette.fill : .clear, in: .rect(cornerRadius: Radius.small))
                .overlay(alignment: .leading) {
                    if isCurrent {
                        Capsule().fill(Palette.primaryText).frame(width: Spacing.hairline)
                    }
                }
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
    }
}

let previewOutline = Outline([
    .init(id: "a", level: 1, title: "AI and legacy system rewrites"),
    .init(id: "b", level: 2, title: "1. The claim"),
    .init(id: "c", level: 2, title: "2. What has actually shipped"),
    .init(id: "d", level: 3, title: "3a. Translation is not modernisation"),
    .init(id: "e", level: 2, title: "Sources"),
])

#Preview("Outline rail", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    OutlineRail(previewOutline, current: "b") { _ in }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .padding(Spacing.large)
        .background(Palette.page)
}

#Preview("Outline rail open", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
    OutlineRail(previewOutline, current: "b", isOpen: true) { _ in }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .padding(Spacing.large)
        .background(Palette.page)
}
