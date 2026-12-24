import SwiftUI

/// Where a list row's parts go at a width: one line with a place each, or two lines where that would squeeze the title.
struct RowShape: Equatable {
    /// The natural widths of the parts a row has; nil for one it hasn't.
    struct Needs: Equatable {
        var context: CGFloat?
        var fact: CGFloat?
        var when: CGFloat?
        var details: CGFloat?
    }

    /// A part's place along the row.
    struct Slot: Equatable {
        let start: CGFloat
        let end: CGFloat
        var width: CGFloat { max(end - start, .zero) }
    }

    let isStacked: Bool
    let title: Slot
    let context: Slot
    let fact: Slot
    let when: Slot

    /// `share`: the title's part of the room it shares with its context. A part that is missing leaves its room to the
    /// one before it; the others stay where every row has them.
    init(width: CGFloat, share: CGFloat, needs: Needs) {
        let gap = Spacing.medium
        let start = IconSize.rowGlyph + gap
        let end = width
        // The ⓘ stands before when, so every page's rows end on one edge.
        let aside = needs.details.map { $0 + gap } ?? .zero
        isStacked = width < Layout.rowStacksBelow
        if isStacked {
            when = Slot(start: end - min(needs.when ?? .zero, Layout.rowWhenWidth), end: end)
            fact = Slot(start: end - min(needs.fact ?? .zero, Layout.rowFactWidth), end: end)
            // With no when, the fact ends the first line in its place.
            let last = needs.when != nil ? when : needs.fact != nil ? fact : nil
            title = Slot(start: start, end: (last.map { $0.start - gap } ?? end) - aside)
            context = Slot(start: start, end: needs.when == nil || needs.fact == nil ? end : fact.start - gap)
        } else {
            when = Slot(start: end - Layout.rowWhenWidth, end: end)
            let factEnd = (needs.when == nil ? end : when.start - gap) - aside
            fact = Slot(start: when.start - gap - aside - Layout.rowFactWidth, end: factEnd)
            let shared = fact.start - gap - start
            context = Slot(start: start + shared * share + gap, end: needs.fact == nil ? factEnd : fact.start - gap)
            title = Slot(start: start, end: needs.context == nil ? context.end : context.start - gap)
        }
    }
}

/// A list row's part, for `RowLayout` to place.
enum RowPart: LayoutValueKey {
    case glyph, title, context, fact, when, details
    static let defaultValue: RowPart? = nil
}

/// Sets a list row's parts by `RowShape`, on their baselines; sized as it lays out, so a resize never lags a frame.
struct RowLayout: SwiftUI.Layout {
    let share: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.replacingUnspecifiedDimensions(by: CGSize(width: Layout.pageColumn, height: .zero)).width
        guard width.isFinite else { return CGSize(width: Layout.pageWideColumn, height: Control.medium) }
        let lines = lines(of: subviews, in: width)
        let text = height(of: lines) + 2 * Spacing.xSmall
        return CGSize(width: width, height: max(text, lines.count > 1 ? Layout.rowTwoLineHeight : Control.medium))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let lines = lines(of: subviews, in: bounds.width)
        var top = bounds.midY - height(of: lines) / 2
        // The glyph and the ⓘ sit by the title, as Reminders' do; the ⓘ right before when.
        let titleMid = top + (lines.first?.height ?? .zero) / 2
        part(.glyph, in: subviews)?.place(
            at: CGPoint(x: bounds.minX + IconSize.rowGlyph / 2, y: titleMid), anchor: .center, proposal: .unspecified)
        // The first line's end: when, or a folded row's fact standing in for it.
        let last = lines.first?.items.last { $0.trails }
        let lastRoom = last.map { min($0.size.width, $0.slot.width) + Spacing.medium } ?? .zero
        part(.details, in: subviews)?.place(
            at: CGPoint(x: bounds.maxX - lastRoom, y: titleMid), anchor: .trailing, proposal: .unspecified)
        for line in lines {
            for item in line.items {
                let x = item.trails ? item.slot.end - item.size.width : item.slot.start
                item.view.place(
                    at: CGPoint(x: bounds.minX + x, y: top + line.ascent - item.ascent),
                    proposal: ProposedViewSize(width: item.slot.width, height: nil))
            }
            top += line.height + Spacing.hairline
        }
    }

    private struct Item {
        let view: LayoutSubview
        let slot: RowShape.Slot
        let trails: Bool
        let size: CGSize
        let ascent: CGFloat

        init(_ view: LayoutSubview, slot: RowShape.Slot, trails: Bool) {
            let dimensions = view.dimensions(in: ProposedViewSize(width: slot.width, height: nil))
            self.view = view
            self.slot = slot
            self.trails = trails
            size = CGSize(width: dimensions.width, height: dimensions.height)
            ascent = dimensions[.firstTextBaseline]
        }
    }

    private struct Line {
        let items: [Item]
        var ascent: CGFloat { items.map(\.ascent).max() ?? .zero }
        var height: CGFloat { ascent + (items.map { $0.size.height - $0.ascent }.max() ?? .zero) }
    }

    private func lines(of subviews: Subviews, in width: CGFloat) -> [Line] {
        func need(_ kind: RowPart) -> CGFloat? {
            part(kind, in: subviews)?.sizeThatFits(.unspecified).width.rounded(.up)
        }
        let shape = RowShape(
            width: width, share: share,
            needs: .init(context: need(.context), fact: need(.fact), when: need(.when), details: need(.details)))
        func item(_ kind: RowPart, _ slot: RowShape.Slot, trails: Bool = false) -> Item? {
            part(kind, in: subviews).map { Item($0, slot: slot, trails: trails) }
        }
        let title = item(.title, shape.title)
        let when = item(.when, shape.when, trails: true)
        let context = item(.context, shape.context)
        let fact = item(.fact, shape.fact, trails: shape.isStacked)
        let lines =
            !shape.isStacked
            ? [[title, context, fact, when]]
            : when == nil ? [[title, fact], [context]] : [[title, when], [context, fact]]
        return lines.map { Line(items: $0.compactMap(\.self)) }.filter { !$0.items.isEmpty }
    }

    private func height(of lines: [Line]) -> CGFloat {
        lines.map(\.height).reduce(.zero, +) + Spacing.hairline * CGFloat(max(lines.count - 1, .zero))
    }

    private func part(_ kind: RowPart, in subviews: Subviews) -> LayoutSubview? {
        subviews.first { $0[RowPart.self] == kind }
    }
}
