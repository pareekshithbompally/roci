import SwiftUI

/// The one loading placeholder (docs/design-system.md §6): grey bars where content will be, each bar shimmering on one
/// beat; lines filling the visible height (or `count` of them in a section), or tiles filling a grid.
public struct Skeleton: View {
    /// Lines (lists, pages, settings) or tiles (grids).
    public enum Style: Sendable {
        case lines, tiles
    }

    private let style: Style
    private let count: Int?

    /// `count`: that many lines or tiles (a section's list, a grid's next page); nil fills the page.
    public init(_ style: Style = .lines, count: Int? = nil) {
        self.style = style
        self.count = count
    }

    public var body: some View {
        Group {
            switch style {
            case .lines:
                if let count {
                    lines(count)
                } else {
                    GeometryReader { geometry in
                        lines(max(Int(geometry.size.height / Layout.skeletonPitch), 1))
                    }
                    .containerRelativeFrame(.vertical, alignment: .top)
                }
            case .tiles:
                TileGrid { ForEach(0..<(count ?? Layout.skeletonTiles), id: \.self) { _ in tile } }
            }
        }
        // One sweep over every bar, masked to them: the bars shimmer, the gaps between them stay still.
        .shimmering()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text("Loading"))
    }

    private func lines(_ count: Int) -> some View {
        VStack(alignment: .leading, spacing: .zero) {
            ForEach(0..<count, id: \.self) { index in
                GeometryReader { geometry in
                    bar.frame(width: geometry.size.width * Self.widths[index % Self.widths.count])
                        .frame(maxHeight: .infinity, alignment: .center)
                }
                .frame(height: Layout.skeletonPitch)
            }
        }
        // Inset as a row's text is, so the bars sit where the rows' words will.
        .padding(.horizontal, Spacing.snug)
    }

    private var bar: some View {
        RoundedRectangle(cornerRadius: Radius.keyCap).fill(Palette.fill).frame(height: Layout.skeletonBar)
    }

    private var tile: some View {
        Palette.fill.aspectRatio(1, contentMode: .fit).clipShape(.rect(cornerRadius: Radius.medium))
    }

    /// The lines' widths, a share of the column each, repeating: varied as text is, never all the same.
    private static let widths: [CGFloat] = [0.92, 0.74, 0.86, 0.58, 0.8, 0.66]
}

#Preview("Skeleton", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    VStack(alignment: .leading, spacing: Spacing.large) {
        Skeleton(count: 4)
        Skeleton(.tiles)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
