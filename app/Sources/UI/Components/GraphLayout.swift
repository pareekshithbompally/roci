import CoreGraphics

/// Where a graph's nodes sit (Fruchterman–Reingold): linked ones close, the rest apart; the same graph always the same way.
enum GraphLayout {
    private static let rounds = 240
    /// How far a node may move in the first round; it shrinks to nothing by the last, so they settle.
    private static let firstStep: CGFloat = 0.1
    /// The pull to the middle that keeps unlinked pieces in view.
    private static let gravity: CGFloat = 0.6
    private static let leastDistance: CGFloat = 0.001
    private static let middle: CGFloat = 0.5

    /// A place for each of `count` nodes, 0…1 across and down; `links` by their places in the list, the first drawn inmost.
    @concurrent static func place(count: Int, links: [(Int, Int)]) async -> [CGPoint] {
        guard count > 1 else { return Array(repeating: CGPoint(x: middle, y: middle), count: count) }
        var places = (0..<count).map { spiral($0, of: count) }
        let spread = (1 / CGFloat(count)).squareRoot()
        for round in 0..<rounds {
            if Task.isCancelled { return places }
            let moves = forces(on: places, links: links, spread: spread)
            let step = firstStep * (1 - CGFloat(round) / CGFloat(rounds))
            for index in places.indices {
                let length = max(hypot(moves[index].dx, moves[index].dy), leastDistance)
                let share = min(length, step) / length
                places[index].x += moves[index].dx * share
                places[index].y += moves[index].dy * share
            }
        }
        return fill(places)
    }

    /// The start: a sunflower's spiral, no two in one place.
    private static func spiral(_ index: Int, of count: Int) -> CGPoint {
        let radius = ((CGFloat(index) + 0.5) / CGFloat(count)).squareRoot() / 2
        let angle = CGFloat(index) * .pi * (3 - CGFloat(5).squareRoot())
        return CGPoint(x: radius * cos(angle), y: radius * sin(angle))
    }

    /// Every pair pushes apart, every link pulls together, and all lean to the middle.
    private static func forces(on places: [CGPoint], links: [(Int, Int)], spread: CGFloat) -> [CGVector] {
        var forces = places.map { CGVector(dx: -$0.x * gravity * spread, dy: -$0.y * gravity * spread) }
        func push(_ a: Int, _ b: Int, _ strength: (_ distance: CGFloat) -> CGFloat) {
            let (dx, dy) = (places[a].x - places[b].x, places[a].y - places[b].y)
            let distance = max(hypot(dx, dy), leastDistance)
            let force = strength(distance) / distance
            forces[a].dx += dx * force
            forces[a].dy += dy * force
            forces[b].dx -= dx * force
            forces[b].dy -= dy * force
        }
        for a in places.indices {
            for b in places.indices.dropFirst(a + 1) { push(a, b) { spread * spread / $0 } }
        }
        for (a, b) in links { push(a, b) { -$0 * $0 / spread } }
        return forces
    }

    /// Stretched to fill 0…1 both ways.
    private static func fill(_ places: [CGPoint]) -> [CGPoint] {
        let (xs, ys) = (places.map(\.x), places.map(\.y))
        guard let left = xs.min(), let right = xs.max(), let top = ys.min(), let bottom = ys.max() else {
            return places
        }
        let (width, height) = (max(right - left, leastDistance), max(bottom - top, leastDistance))
        return places.map { CGPoint(x: ($0.x - left) / width, y: ($0.y - top) / height) }
    }
}
