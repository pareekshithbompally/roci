import SwiftUI

/// Where a scrolling page was left, kept by its model so it opens there again (docs/UI.md §6). Not observed: scrolling
/// redraws nothing.
@MainActor
public final class PagePlace {
    /// Rows of uneven height (turns) hold the place by a row, as their offset is only an estimate until they are drawn;
    /// other pages by how far down they are.
    let holdsRows: Bool
    /// How far down it is, points.
    private var offset: CGFloat = 0
    /// Its end shows.
    private var isAtEnd = false
    /// The view's height, points; 0 until it is laid out.
    public private(set) var viewportHeight: CGFloat = 0
    /// What stands over the rows (`DestinationPage`'s lead) shows: down to there the offset is exact.
    private var showsLead = false
    /// The rows in view, as the scroll view last named them, and where each was last seen in it.
    private var visible: Set<String> = []
    private var frames: [String: CGRect] = [:]

    public init(holdsRows: Bool = false) {
        self.holdsRows = holdsRows
    }

    /// Where a page opens, taken once as its view is made: the page's own first layout then moves the place on.
    public enum Spot: Sendable {
        case top, end
        case offset(CGFloat)
        case row(String, anchor: UnitPoint)

        /// The scroll position a page starts with, before it draws.
        public var position: ScrollPosition {
            var position = ScrollPosition(idType: String.self)
            scroll(&position)
            return position
        }

        /// Scrolls there; again as the page appears, when the rows around it have their real heights.
        public func scroll(_ position: inout ScrollPosition) {
            switch self {
            case .top: break
            case .end: position.scrollTo(edge: .bottom)
            case .offset(let y): position.scrollTo(y: y)
            case .row(let row, let anchor): position.scrollTo(id: row, anchor: anchor)
            }
        }
    }

    /// Where a page that reads from its top opens: where it was left.
    var spot: Spot {
        if !showsLead, let held { return held }
        return offset > 0 ? .offset(offset) : .top
    }

    /// Where a conversation opens: its end, unless it was left further up and `last` is still its last row.
    public func spot(last: String?) -> Spot {
        guard !isAtEnd, let last, last == self.last else { return .end }
        return held ?? .end
    }

    /// The conversation's last row as it was left.
    private var last: String?

    /// The top row in view, laid back where it was: an anchor lays one point of a row on the same point of the view, so a
    /// row exactly as tall as the view has none to give and the next is used.
    private var held: Spot? {
        let rows = frames.filter { visible.contains($0.key) && abs(viewportHeight - $0.value.height) > 1 }
        guard let (row, frame) = rows.min(by: { $0.value.minY < $1.value.minY }) else { return nil }
        return .row(row, anchor: UnitPoint(x: UnitPoint.top.x, y: frame.minY / (viewportHeight - frame.height)))
    }

    /// What the scroll view shows now.
    struct Geometry: Equatable {
        let offset: CGFloat
        let height: CGFloat
        let isAtEnd: Bool

        init(_ geometry: ScrollGeometry) {
            offset = geometry.contentOffset.y + geometry.contentInsets.top
            height = geometry.containerSize.height
            isAtEnd = geometry.visibleRect.maxY >= geometry.contentSize.height - Layout.atBottomTolerance
        }
    }

    fileprivate func scrolled(_ geometry: Geometry) {
        offset = max(geometry.offset, 0)
        viewportHeight = geometry.height
        isAtEnd = geometry.isAtEnd
    }

    /// These rows show now; none while the page goes away, which keeps the ones before.
    fileprivate func shows(_ rows: [String]) {
        guard !rows.isEmpty else { return }
        visible = Set(rows)
        frames = frames.filter { visible.contains($0.key) }
    }

    fileprivate func moved(_ row: String, to frame: CGRect) { frames[row] = frame }

    fileprivate func leads(_ isVisible: Bool) { showsLead = isVisible }

    fileprivate func ends(_ last: String?) { self.last = last }
}

extension EnvironmentValues {
    /// The place of the page around a row.
    @Entry fileprivate var pagePlace: PagePlace?
}

extension View {
    /// On a scroll view: keeps `place` where the reader is, its rows marked `holdsPlace`; `last` is a conversation's
    /// last row.
    public func keepsPlace(_ place: PagePlace?, last: String? = nil) -> some View {
        onScrollGeometryChange(for: PagePlace.Geometry.self) {
            PagePlace.Geometry($0)
        } action: { _, geometry in
            place?.scrolled(geometry)
        }
        .onScrollTargetVisibilityChange(idType: String.self, threshold: .zero) { place?.shows($0) }
        .onChange(of: last, initial: true) { place?.ends(last) }
        .environment(\.pagePlace, place)
    }

    /// On what stands over a page's rows.
    func leadsPlace() -> some View {
        modifier(PlaceLead())
    }

    /// On a row of a page whose place `holdsRows`: the place can be held by it, under its scroll id `row`.
    public func holdsPlace(_ row: String) -> some View {
        modifier(PlaceRow(row: row))
    }
}

private struct PlaceLead: ViewModifier {
    @Environment(\.pagePlace) private var place

    func body(content: Content) -> some View {
        content.onGeometryChange(for: Bool.self) {
            $0.frame(in: .scrollView(axis: .vertical)).maxY > 0
        } action: {
            place?.leads($0)
        }
    }
}

private struct PlaceRow: ViewModifier {
    let row: String
    @Environment(\.pagePlace) private var place

    func body(content: Content) -> some View {
        content.onGeometryChange(for: CGRect.self) {
            $0.frame(in: .scrollView(axis: .vertical))
        } action: {
            place?.moved(row, to: $0)
        }
    }
}
