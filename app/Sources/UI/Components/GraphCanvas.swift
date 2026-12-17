import SwiftUI

/// A thing on a `GraphCanvas`: its name, its kind's colour, and how central it is (0…1), which sizes it.
public struct GraphPoint: Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    public let tint: Color
    public let weight: Double

    public init(id: String, title: String, tint: Color, weight: Double) {
        self.id = id
        self.title = title
        self.tint = tint
        self.weight = weight
    }
}

/// A link between two points, by their ids.
public struct GraphLink: Hashable, Sendable {
    public let source: String
    public let target: String

    public init(source: String, target: String) {
        self.source = source
        self.target = target
    }
}

/// Things and their links as a map: click to light what one touches, double-click to open it, drag to move, pinch to zoom.
public struct GraphCanvas: View {
    private let points: [GraphPoint]
    private let links: [GraphLink]
    private let matches: Set<String>?
    @Binding private var selection: String?
    private let onOpen: (String) -> Void
    /// Where each point sits, 0…1 across and down; empty until laid out.
    @State private var places: [String: CGPoint] = [:]
    @State private var zoom = CGFloat(1)
    @State private var offset = CGSize.zero
    @GestureState private var pinch = CGFloat(1)
    @GestureState private var drag = CGSize.zero

    /// `points`: the most central first (their names are drawn first); `matches`: a search's, lit while nothing is selected.
    public init(
        points: [GraphPoint], links: [GraphLink], matches: Set<String>? = nil, selection: Binding<String?>,
        onOpen: @escaping (String) -> Void
    ) {
        self.points = points
        self.links = links
        self.matches = matches
        _selection = selection
        self.onOpen = onOpen
    }

    /// What the layout depends on: a new name or colour moves nothing.
    private struct Shape: Hashable {
        let ids: [String]
        let links: [GraphLink]
    }

    public var body: some View {
        GeometryReader { area in
            let spots = spots(in: area.size)
            Canvas { context, _ in draw(in: context, at: spots, size: area.size) }
                .contentShape(.rect)
                .onTapGesture(count: 2) { location in
                    if let id = point(at: location, in: spots) { onOpen(id) } else { showWhole() }
                }
                .onTapGesture { location in selection = point(at: location, in: spots) }
                .gesture(move.simultaneously(with: magnify))
                .accessibilityChildren {
                    ForEach(points) { point in
                        Button(point.title) { onOpen(point.id) }
                    }
                }
        }
        .clipped()
        .motion(Motion.standard, value: places.isEmpty)
        .task(id: Shape(ids: points.map(\.id), links: links)) { await layOut() }
    }

    // MARK: Layout

    private func layOut() async {
        let ids = points.map(\.id)
        let order = Dictionary(uniqueKeysWithValues: ids.enumerated().map { ($1, $0) })
        let pairs = links.compactMap { link -> (Int, Int)? in
            guard let source = order[link.source], let target = order[link.target], source != target else { return nil }
            return (source, target)
        }
        let laid = await GraphLayout.place(count: ids.count, links: pairs)
        guard !Task.isCancelled else { return }
        places = Dictionary(uniqueKeysWithValues: zip(ids, laid))
    }

    /// Where each point is drawn in `size`, zoomed and moved.
    private func spots(in size: CGSize) -> [String: CGPoint] {
        let scale = clamped(zoom * pinch)
        let (width, height) = (size.width - 2 * Layout.graphInset, size.height - 2 * Layout.graphInset)
        return places.mapValues { place in
            CGPoint(
                x: size.width / 2 + (place.x - 0.5) * width * scale + offset.width + drag.width,
                y: size.height / 2 + (place.y - 0.5) * height * scale + offset.height + drag.height)
        }
    }

    private func clamped(_ scale: CGFloat) -> CGFloat {
        min(max(scale, Layout.graphZoom.lowerBound), Layout.graphZoom.upperBound)
    }

    // MARK: Gestures

    private var move: some Gesture {
        DragGesture()
            .updating($drag) { value, drag, _ in drag = value.translation }
            .onEnded {
                offset.width += $0.translation.width
                offset.height += $0.translation.height
            }
    }

    private var magnify: some Gesture {
        MagnifyGesture()
            .updating($pinch) { value, pinch, _ in pinch = value.magnification }
            .onEnded { zoom = clamped(zoom * $0.magnification) }
    }

    private func showWhole() {
        zoom = 1
        offset = .zero
    }

    /// The point a click at `location` means: the closest one in reach.
    private func point(at location: CGPoint, in spots: [String: CGPoint]) -> String? {
        let reached = points.compactMap { point -> (id: String, distance: CGFloat)? in
            guard let spot = spots[point.id] else { return nil }
            let distance = hypot(spot.x - location.x, spot.y - location.y)
            return distance <= radius(of: point) + Layout.graphTapReach ? (point.id, distance) : nil
        }
        return reached.min { $0.distance < $1.distance }?.id
    }

    // MARK: Drawing

    /// What stands out: the selected point and what it touches, else the search's matches; nil: everything.
    private var lit: Set<String>? {
        guard let selection, points.contains(where: { $0.id == selection }) else { return matches }
        let touching = links.filter { touches($0, selection) }
        return Set(touching.flatMap { [$0.source, $0.target] } + [selection])
    }

    private func touches(_ link: GraphLink, _ id: String?) -> Bool { link.source == id || link.target == id }

    private func radius(of point: GraphPoint) -> CGFloat {
        let range = Layout.graphNodeRadius
        return range.lowerBound + (range.upperBound - range.lowerBound) * CGFloat(point.weight.squareRoot())
    }

    private func draw(in context: GraphicsContext, at spots: [String: CGPoint], size: CGSize) {
        let lit = lit
        var (quiet, strong) = (Path(), Path())
        for link in links {
            guard let source = spots[link.source], let target = spots[link.target] else { continue }
            var line = Path()
            line.move(to: source)
            line.addLine(to: target)
            if touches(link, selection) { strong.addPath(line) } else { quiet.addPath(line) }
        }
        context.stroke(quiet, with: .color(Palette.hairline), lineWidth: Spacing.pixel)
        context.stroke(strong, with: .color(Palette.accent), lineWidth: Spacing.pixel)
        for point in points {
            guard let spot = spots[point.id] else { continue }
            let radius = radius(of: point)
            let circle = Path(
                ellipseIn: CGRect(x: spot.x - radius, y: spot.y - radius, width: radius * 2, height: radius * 2))
            let isLit = lit?.contains(point.id) ?? true
            context.fill(circle, with: .color(isLit ? point.tint : point.tint.opacity(Palette.graphUnlit)))
            if point.id == selection {
                context.stroke(circle, with: .color(Palette.primaryText), lineWidth: Spacing.hairline)
            }
        }
        drawNames(in: context, at: spots, lit: lit, within: size)
    }

    /// Names under their points, the most central first; one that would cover another is left out until zoomed in.
    private func drawNames(
        in context: GraphicsContext, at spots: [String: CGPoint], lit: Set<String>?, within area: CGSize
    ) {
        let ground = CGRect(origin: .zero, size: area)
        var taken: [CGRect] = []
        let shown = points.filter { lit?.contains($0.id) ?? true }
        for point in shown.filter({ $0.id == selection }) + shown.filter({ $0.id != selection }) {
            guard let spot = spots[point.id] else { continue }
            // Off the map, or under a name already drawn: not even measured, so a drag stays smooth.
            let top = CGPoint(x: spot.x, y: spot.y + radius(of: point) + Spacing.hairline)
            guard ground.contains(top), !taken.contains(where: { $0.contains(top) }) else { continue }
            let name = context.resolve(
                Text(verbatim: short(point.title)).font(Typography.caption.font()).foregroundStyle(Palette.primaryText))
            let size = name.measure(in: area)
            let frame = CGRect(
                origin: CGPoint(x: top.x - size.width / 2, y: top.y),
                size: size)
            guard !taken.contains(where: frame.intersects) else { continue }
            taken.append(frame)
            context.draw(name, in: frame)
        }
    }

    private func short(_ title: String) -> String {
        title.count <= Layout.graphLabelCharacters ? title : title.prefix(Layout.graphLabelCharacters) + "…"
    }
}

#Preview("Graph canvas", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    @Previewable @State var selection: String? = "priya"
    let names = ["priya", "acme", "launch", "dana", "pricing", "review", "sync"]
    GraphCanvas(
        points: names.enumerated().map { index, name in
            GraphPoint(
                id: name, title: name.capitalized, tint: Palette.categories[index % 3], weight: 1 / Double(index + 1))
        },
        links: [("priya", "acme"), ("priya", "launch"), ("dana", "launch"), ("review", "pricing"), ("priya", "review")]
            .map { GraphLink(source: $0.0, target: $0.1) },
        selection: $selection, onOpen: { _ in }
    )
    .background(Palette.page)
}
