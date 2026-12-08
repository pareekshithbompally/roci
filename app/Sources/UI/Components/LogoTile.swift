import AppKit
import SwiftUI

/// A brand's logo tile, as the old app drew it: a rounded square (corners 22% of its size) with a faint edge, at the
/// list-art size by default (docs/design-system.md §5). `working`: its model is loading or replying, and a light runs
/// round the tile, just outside it, so the tile never moves.
public struct LogoTile: View {
    private let name: String
    private let size: CGFloat
    private let working: Bool

    public init(_ name: String, size: CGFloat = IconSize.medium, working: Bool = false) {
        self.name = name
        self.size = size
        self.working = working
    }

    public var body: some View {
        tile.overlay {
            if working { WorkingRing(corner: size * Radius.tileCorner).padding(-Layout.workingRing) }
        }
    }

    private var tile: some View {
        Art.logo(name)
            .resizable()
            .interpolation(.high)
            .frame(width: size, height: size)
            .clipShape(.rect(cornerRadius: size * Radius.tileCorner, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: size * Radius.tileCorner, style: .continuous)
                    .strokeBorder(Palette.logoEdge)
            )
            .accessibilityHidden(true)
    }

    /// The tile drawn into an image at `size`, for native menus (which draw images, not views).
    @MainActor public static func menuImage(_ name: String, size: CGFloat = IconSize.small) -> Image {
        let renderer = ImageRenderer(content: LogoTile(name, size: size))
        renderer.scale = NSScreen.main?.backingScaleFactor ?? 2
        guard let image = renderer.nsImage else { return Art.logo(name) }
        return Image(nsImage: image)
    }
}

/// A light running round a tile: a ring just outside it, lit by a sweep (info into the accent) turning under it. The
/// turn is one endless animation (`Motion.workingRingTurn`), so it never waits on the app's work; a still, lit ring under
/// Reduce Motion.
private struct WorkingRing: View {
    let corner: CGFloat
    @Environment(\.accessibilityReduceMotion) private var reduceMotionSetting
    @Environment(\.motionHeld) private var motionHeld
    @State private var turned = false

    private static let light = Gradient(colors: [.clear, Palette.info, Palette.copper, .clear])
    private static let fullTurn = 360.0
    /// The turning sweep is a square; at a slant its corners must still reach past the ring's.
    private static let cover = 2.0.squareRoot()

    var body: some View {
        AngularGradient(gradient: Self.light, center: .center)
            .scaleEffect(Self.cover)
            .rotationEffect(.degrees(turned ? Self.fullTurn : 0))
            .mask {
                RoundedRectangle(cornerRadius: corner + Layout.workingRing, style: .continuous)
                    .strokeBorder(lineWidth: Layout.workingRing)
            }
            .onAppear {
                guard !reduceMotionSetting, !motionHeld else { return }
                withAnimation(Motion.workingRingTurn) { turned = true }
            }
            .accessibilityHidden(true)
    }
}

#Preview("Logo tiles") {
    HStack(spacing: Spacing.small) {
        ForEach(["openai", "anthropic", "gemini", "llamacpp", "ollama", "device-mac", "ai"], id: \.self) {
            LogoTile($0)
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
}

#Preview("Logo tile working") {
    HStack(spacing: Spacing.large) {
        LogoTile("openai", size: IconSize.small, working: true)
        LogoTile("anthropic", working: true)
    }
    .motionStill(true)
    .padding(Spacing.large)
    .background(Palette.page)
}
