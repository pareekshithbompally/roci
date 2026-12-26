import SwiftUI

/// The app's mark (the ship's lit and shaded wings, from the icon's paths); `tint` draws it in one colour.
public struct AppMark: View {
    private let size: CGFloat
    private let tint: Color?

    public init(size: CGFloat = IconSize.small, tint: Color? = nil) {
        self.size = size
        self.tint = tint
    }

    public var body: some View {
        ZStack {
            Wing(spread: -1).fill(tint ?? Palette.shipLight)
            Wing(spread: 1).fill(tint ?? Palette.shipShade)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// The mark as a solid ship, `turn`ed about its own length: four wings, so it is never thin; copper to `fill`, from the tail.
struct RollingMark: View, Animatable {
    let size: CGFloat
    var turn: Angle
    var fill: CGFloat

    nonisolated var animatableData: Double {
        get { turn.radians }
        set { turn = .radians(newValue) }
    }

    /// The wings' places round the ship, in quarter turns; the first and third are the mark's own two.
    private static let wings = 0..<4

    var body: some View {
        ZStack {
            wings { _ in Palette.primaryText }
            wings { Palette.shipLight.mix(with: Palette.shipShade, by: (1 + $0) / 2) }
                .mask(alignment: .bottom) { Rectangle().frame(height: size * fill) }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    /// Each wing as it stands now, the nearest over the rest, coloured by how far it reaches to starboard.
    private func wings(_ color: @escaping (_ spread: Double) -> Color) -> some View {
        ZStack {
            ForEach(Self.wings, id: \.self) { quarter in
                let angle = turn.radians + Double(quarter) * .pi / 2
                Wing(spread: cos(angle)).fill(color(cos(angle))).zIndex(sin(angle))
            }
        }
    }
}

/// One wing, in the icon's coordinates (centred, about 370 wide by 450 high) scaled to the frame.
private struct Wing: Shape {
    /// How far it reaches to the side: 1 full to starboard, -1 to port, less as it turns away.
    let spread: CGFloat

    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.move(to: point(0, -272, spread))
        path.addQuadCurve(to: point(10.5, -274, spread), control: point(0, -300, spread))
        path.addLine(to: point(173.5, 129.2, spread))
        path.addQuadCurve(to: point(151.1, 149.5, spread), control: point(190, 170, spread))
        path.addLine(to: point(26.5, 84, spread))
        path.addQuadCurve(to: point(0, 40, spread), control: point(0, 70, spread))
        path.closeSubpath()
        let scale = min(rect.width / Self.iconWidth, rect.height / Self.iconHeight)
        let transform = CGAffineTransform(translationX: rect.midX, y: rect.midY + Self.iconCentreDrop * scale)
            .scaledBy(x: scale, y: scale)
        return path.applying(transform)
    }

    /// The icon's drawing space (-190…190 by -300…170) and how far its centre sits below the frame's.
    private static let iconWidth: CGFloat = 390
    private static let iconHeight: CGFloat = 480
    private static let iconCentreDrop: CGFloat = 65

    private func point(_ x: CGFloat, _ y: CGFloat, _ spread: CGFloat) -> CGPoint {
        CGPoint(x: x * spread, y: y)
    }
}

#Preview("Mark") {
    HStack(spacing: Spacing.large) {
        AppMark(size: IconSize.small)
        AppMark(size: IconSize.xLarge)
        RollingMark(size: IconSize.xLarge, turn: .zero, fill: 0.5)
        RollingMark(size: IconSize.xLarge, turn: .degrees(60), fill: 1)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
