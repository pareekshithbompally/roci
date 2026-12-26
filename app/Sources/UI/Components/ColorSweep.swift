import SwiftUI

/// The app's colours from a page's top edge, fading into the page: under an item page's banner, and on the welcome page.
public struct ColorSweep: View {
    private let height: CGFloat

    public init(height: CGFloat) {
        self.height = height
    }

    public var body: some View {
        MeshGradient(
            width: Banner.columns, height: Banner.rows, points: Banner.points, colors: Banner.colors,
            colorSpace: .perceptual
        )
        .mask { Banner.fade }
        .frame(height: height)
        .ignoresSafeArea(edges: [.top, .horizontal])
        .accessibilityHidden(true)
        .allowsHitTesting(false)
    }
}

#Preview("Colour sweep") {
    ColorSweep(height: Layout.welcomeSweep)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(Palette.page)
}
