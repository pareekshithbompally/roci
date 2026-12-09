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
            Wing(side: .port).fill(tint ?? Palette.shipLight)
            Wing(side: .starboard).fill(tint ?? Palette.shipShade)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// One wing, in the icon's coordinates (centred, about 370 wide by 450 high) scaled to the frame.
private struct Wing: Shape {
    enum Side { case port, starboard }
    let side: Side

    func path(in rect: CGRect) -> Path {
        let mirror: CGFloat = side == .starboard ? 1 : -1
        var path = Path()
        path.move(to: point(0, -272, mirror))
        path.addQuadCurve(to: point(10.5, -274, mirror), control: point(0, -300, mirror))
        path.addLine(to: point(173.5, 129.2, mirror))
        path.addQuadCurve(to: point(151.1, 149.5, mirror), control: point(190, 170, mirror))
        path.addLine(to: point(26.5, 84, mirror))
        path.addQuadCurve(to: point(0, 40, mirror), control: point(0, 70, mirror))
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

    private func point(_ x: CGFloat, _ y: CGFloat, _ mirror: CGFloat) -> CGPoint {
        CGPoint(x: x * mirror, y: y)
    }
}

#Preview("Mark") {
    HStack(spacing: Spacing.large) {
        AppMark(size: IconSize.small)
        AppMark(size: IconSize.xLarge)
    }
    .padding(Spacing.large)
    .background(Palette.page)
}
