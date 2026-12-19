import SwiftUI

extension View {
    /// A grid of dots behind the view, the ones round the pointer lit in the accent.
    public func dotGround() -> some View {
        modifier(DotGround())
    }
}

/// Where the pointer is over the view; nil once it leaves. Only the lit layer reads it, so nothing else redraws.
@Observable @MainActor
private final class Pointer {
    var location: CGPoint?
}

private struct DotGround: ViewModifier {
    @State private var pointer = Pointer()

    func body(content: Content) -> some View {
        content
            .background {
                ZStack {
                    RestingDots()
                    LitDots(pointer: pointer)
                }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
            .onContinuousHover { phase in
                switch phase {
                case .active(let location): pointer.location = location
                case .ended: pointer.location = nil
                }
            }
    }
}

/// Every dot, still: drawn again only when the view resizes.
private struct RestingDots: View {
    var body: some View {
        Canvas { context, size in
            var dots = Path()
            for centre in DotGrid.centres(in: CGRect(origin: .zero, size: size)) {
                dots.addEllipse(in: DotGrid.dot(at: centre))
            }
            context.fill(dots, with: .color(Palette.dotRest))
        }
    }
}

/// The dots within reach of the pointer, brightest under it.
private struct LitDots: View {
    let pointer: Pointer

    var body: some View {
        Canvas { context, size in
            guard let location = pointer.location else { return }
            let reach = CGRect(origin: location, size: .zero).insetBy(dx: -Dots.reach, dy: -Dots.reach)
            for centre in DotGrid.centres(in: reach.intersection(CGRect(origin: .zero, size: size))) {
                let nearness = 1 - hypot(centre.x - location.x, centre.y - location.y) / Dots.reach
                guard nearness > 0 else { continue }
                context.fill(
                    Path(ellipseIn: DotGrid.dot(at: centre)),
                    with: .color(Palette.dotLit.opacity(nearness * nearness)))
            }
        }
    }
}

/// The grid both layers share, so a lit dot lands on its resting one.
private enum DotGrid {
    /// The centres inside `area`, on the grid from the view's top leading corner.
    static func centres(in area: CGRect) -> [CGPoint] {
        guard !area.isNull, !area.isEmpty else { return [] }
        let columns = steps(from: area.minX, to: area.maxX)
        return steps(from: area.minY, to: area.maxY).flatMap { y in columns.map { CGPoint(x: $0, y: y) } }
    }

    static func dot(at centre: CGPoint) -> CGRect {
        CGRect(x: centre.x - Dots.size / 2, y: centre.y - Dots.size / 2, width: Dots.size, height: Dots.size)
    }

    /// The grid's lines between `start` and `end`, half a pitch in from the edge.
    private static func steps(from start: CGFloat, to end: CGFloat) -> [CGFloat] {
        let half = Dots.pitch / 2
        let first = ((start - half) / Dots.pitch).rounded(.up) * Dots.pitch + half
        return Array(stride(from: first, through: end, by: Dots.pitch))
    }
}

#Preview("Dot ground") {
    Text(verbatim: "Hover me").frame(width: Layout.paneWidth, height: Layout.paneWidth).dotGround()
        .background(Palette.page)
}
