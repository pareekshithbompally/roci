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

/// The mark as the connection's sign: copper while connected; grey with a cross while not, each turning into the other.
struct ConnectionMark: View {
    @ScaledSize private var size: CGFloat
    private let isConnected: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(size: CGFloat, isConnected: Bool) {
        _size = ScaledSize(wrappedValue: size, limit: Layout.controlGrowth)
        self.isConnected = isConnected
    }

    var body: some View {
        ZStack {
            Wing(spread: -1).fill(isConnected ? Palette.shipLight : Palette.secondaryText)
            Wing(spread: 1).fill(isConnected ? Palette.shipShade : Palette.tertiaryText)
            // The room round the cross, cut out of the ship.
            part(CrossRoom()).blendMode(.destinationOut)
        }
        .compositingGroup()
        .overlay { part(Cross()).foregroundStyle(Palette.primaryText) }
        .frame(width: size, height: size)
        .motion(Motion.standard, value: isConnected)
        .accessibilityHidden(true)
    }

    /// A part of the cross: there only without a connection.
    private func part(_ shape: some Shape) -> some View {
        shape
            .scaleEffect(isConnected && !reduceMotion ? Motion.crossScale : 1, anchor: IconSpace.crossAnchor)
            .opacity(isConnected ? 0 : 1)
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

/// The icon's drawing space (-190…190 by -300…170), and how it is laid in a frame.
private enum IconSpace {
    private static let width: CGFloat = 390
    private static let height: CGFloat = 480
    /// How far the space's centre sits below the frame's.
    private static let centreDrop: CGFloat = 65
    /// The cross: on the starboard wing's foot.
    static let crossAcross: CGFloat = 130
    static let crossDown: CGFloat = 100
    /// Where that is in a square frame, which the space's height fills.
    static let crossAnchor = UnitPoint(
        x: UnitPoint.center.x + crossAcross / height, y: UnitPoint.center.y + (crossDown + centreDrop) / height)

    static func lay(_ path: Path, in rect: CGRect) -> Path {
        let scale = min(rect.width / width, rect.height / height)
        let transform = CGAffineTransform(translationX: rect.midX, y: rect.midY + centreDrop * scale)
            .scaledBy(x: scale, y: scale)
        return path.applying(transform)
    }
}

/// The cross of a lost connection, in the icon's coordinates.
private struct Cross: Shape {
    private static let arm: CGFloat = 48
    private static let thickness: CGFloat = 42

    func path(in rect: CGRect) -> Path {
        var path = Path()
        for reach in [-Self.arm, Self.arm] {
            path.move(to: CGPoint(x: IconSpace.crossAcross - reach, y: IconSpace.crossDown - Self.arm))
            path.addLine(to: CGPoint(x: IconSpace.crossAcross + reach, y: IconSpace.crossDown + Self.arm))
        }
        let stroke = StrokeStyle(lineWidth: Self.thickness, lineCap: .round)
        return IconSpace.lay(path.strokedPath(stroke), in: rect)
    }
}

/// The disc cleared round the cross.
private struct CrossRoom: Shape {
    private static let radius: CGFloat = 98

    func path(in rect: CGRect) -> Path {
        let centre = CGRect(x: IconSpace.crossAcross, y: IconSpace.crossDown, width: .zero, height: .zero)
        let disc = centre.insetBy(dx: -Self.radius, dy: -Self.radius)
        return IconSpace.lay(Path(ellipseIn: disc), in: rect)
    }
}

/// One wing, in the icon's coordinates.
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
        return IconSpace.lay(path, in: rect)
    }

    private func point(_ x: CGFloat, _ y: CGFloat, _ spread: CGFloat) -> CGPoint {
        CGPoint(x: x * spread, y: y)
    }
}

#Preview("Connection mark") {
    HStack(spacing: Spacing.large) {
        ForEach([IconSize.connection, IconSize.banner], id: \.self) { size in
            ConnectionMark(size: size, isConnected: false)
            ConnectionMark(size: size, isConnected: true)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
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
