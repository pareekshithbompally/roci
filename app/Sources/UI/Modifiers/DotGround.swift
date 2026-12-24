import SwiftUI

extension View {
    /// A grid of dots behind the view, lit in copper by a glow that drifts after the pointer and leaves a cooling trail.
    public func dotGround() -> some View {
        modifier(DotGround())
    }
}

private struct DotGround: ViewModifier {
    @State private var glow = DotGlow()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld

    func body(content: Content) -> some View {
        content
            .background {
                ZStack {
                    RestingDots()
                    LitDots(glow: glow)
                }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
            .onContinuousHover { phase in
                let isStill = reduceMotion || motionHeld
                switch phase {
                case .active(let location): glow.follow(location, isStill: isStill)
                case .ended: glow.follow(nil, isStill: isStill)
                }
            }
    }
}

/// The glow: a spring after the pointer, and the heat of each dot it has passed. Only the lit layer reads it.
@Observable @MainActor
private final class DotGlow {
    /// How lit each dot is, 0 to 1; one that has cooled is gone.
    private(set) var heat: [DotGrid.Cell: Double] = [:]
    /// Something still moves or cools: the lit layer draws each frame only then.
    private(set) var isMoving = false
    /// Where the pointer is; nil once it has left.
    @ObservationIgnored private var pointer: CGPoint?
    @ObservationIgnored private var centre = CGPoint.zero
    @ObservationIgnored private var velocity = CGPoint.zero.animatableData
    @ObservationIgnored private var lastStep: Date?

    /// The pointer is at `location`, or has left; `isStill` (Reduce Motion) lights the dots round it with no drift or trail.
    func follow(_ location: CGPoint?, isStill: Bool) {
        // It comes in where the pointer does, never from where it last left.
        if pointer == nil, let location { (centre, velocity) = (location, CGPoint.zero.animatableData) }
        pointer = location
        if isStill {
            centre = location ?? centre
            heat = litByGlow()
            isMoving = false
        } else if !isMoving {
            lastStep = nil
            isMoving = true
        }
    }

    /// Moves the glow and every dot's heat on to `now`.
    func step(to now: Date) {
        defer { lastStep = now }
        guard isMoving, let lastStep else { return }
        let elapsed = min(max(now.timeIntervalSince(lastStep), .zero), Dots.longestStep)
        drift(by: elapsed)
        let goals = litByGlow()
        heat = Set(heat.keys).union(goals.keys).reduce(into: [:]) { next, cell in
            let (current, goal) = (heat[cell] ?? .zero, goals[cell] ?? .zero)
            let pace = goal > current ? Dots.warming : Dots.cooling
            let warmed = current + (goal - current) * (1 - exp(-elapsed / pace))
            if max(warmed, goal) > Dots.restingHeat { next[cell] = warmed }
        }
        isMoving = !isAtRest(goals)
    }

    private func drift(by elapsed: TimeInterval) {
        guard let pointer else { return }
        var place = centre.animatableData
        Dots.drift.update(value: &place, velocity: &velocity, target: pointer.animatableData, deltaTime: elapsed)
        centre.animatableData = place
    }

    /// How lit the glow alone makes the dots round it: most at its centre, none at its reach or with the pointer gone.
    private func litByGlow() -> [DotGrid.Cell: Double] {
        guard pointer != nil else { return [:] }
        let area = CGRect(origin: centre, size: .zero).insetBy(dx: -Dots.reach, dy: -Dots.reach)
        return DotGrid.cells(in: area).reduce(into: [:]) { lit, cell in
            let dot = DotGrid.point(of: cell)
            let nearness = 1 - hypot(dot.x - centre.x, dot.y - centre.y) / Dots.reach
            if nearness > 0 { lit[cell] = nearness }
        }
    }

    /// The glow has reached the pointer and every dot is as lit as it leaves them.
    private func isAtRest(_ goals: [DotGrid.Cell: Double]) -> Bool {
        guard let pointer else { return heat.isEmpty }
        let distance = hypot(pointer.x - centre.x, pointer.y - centre.y)
        let speed = hypot(velocity.first, velocity.second)
        return distance < Dots.restingMotion && speed < Dots.restingMotion
            && heat.allSatisfy { abs($0.value - (goals[$0.key] ?? .zero)) <= Dots.restingHeat }
    }
}

/// Every dot, still: drawn again only when the view resizes.
private struct RestingDots: View {
    var body: some View {
        Canvas { context, size in
            var dots = Path()
            for cell in DotGrid.cells(in: CGRect(origin: .zero, size: size)) {
                dots.addEllipse(in: DotGrid.dot(at: cell, width: Dots.size))
            }
            context.fill(dots, with: .color(Palette.dotRest))
        }
    }
}

/// The dots the glow has warmed, each brighter and a little larger the hotter it is.
private struct LitDots: View {
    let glow: DotGlow

    var body: some View {
        TimelineView(.animation(paused: !glow.isMoving)) { timeline in
            let heat = glow.heat
            Canvas { context, _ in
                for (cell, warmth) in heat {
                    let width = Dots.size + (Dots.litSize - Dots.size) * warmth
                    context.fill(
                        Path(ellipseIn: DotGrid.dot(at: cell, width: width)),
                        with: .color(Palette.dotLit.opacity(warmth)))
                }
            }
            .onChange(of: timeline.date) { _, now in glow.step(to: now) }
        }
    }
}

/// The grid both layers share, so a lit dot lands on its resting one.
private enum DotGrid {
    /// A dot's place in the grid, from the view's top leading corner.
    struct Cell: Hashable {
        let column: Int
        let row: Int
    }

    /// The dots whose centres are inside `area`.
    static func cells(in area: CGRect) -> [Cell] {
        guard !area.isNull, !area.isEmpty else { return [] }
        let columns = steps(from: area.minX, to: area.maxX)
        return steps(from: area.minY, to: area.maxY).flatMap { row in columns.map { Cell(column: $0, row: row) } }
    }

    /// Half a pitch in from the edge, then one pitch apart.
    static func point(of cell: Cell) -> CGPoint {
        CGPoint(x: (CGFloat(cell.column) + 0.5) * Dots.pitch, y: (CGFloat(cell.row) + 0.5) * Dots.pitch)
    }

    static func dot(at cell: Cell, width: CGFloat) -> CGRect {
        let centre = point(of: cell)
        return CGRect(x: centre.x - width / 2, y: centre.y - width / 2, width: width, height: width)
    }

    /// The grid's lines between `start` and `end`, none before the edge.
    private static func steps(from start: CGFloat, to end: CGFloat) -> [Int] {
        let first = max(Int((start / Dots.pitch - 0.5).rounded(.up)), .zero)
        let last = Int((end / Dots.pitch - 0.5).rounded(.down))
        return first <= last ? Array(first...last) : []
    }
}

#Preview("Dot ground") {
    Text(verbatim: "Hover me").frame(width: Layout.paneWidth, height: Layout.paneWidth).dotGround()
        .background(Palette.page)
}
