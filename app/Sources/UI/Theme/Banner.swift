import SwiftUI

/// An item page's banner as drawn: a still sweep of colour that fades into the page.
enum Banner {
    /// The mesh: five colours across, three rows, the middle one pulled so no edge runs straight down.
    static let columns = 5
    static let rows = 3
    static let points: [SIMD2<Float>] = [
        [0, 0], [0.24, 0], [0.5, 0], [0.76, 0], [1, 0],
        [0, 0.5], [0.3, 0.42], [0.46, 0.56], [0.7, 0.44], [1, 0.5],
        [0, 1], [0.2, 1], [0.54, 1], [0.8, 1], [1, 1],
    ]
    static let colors = Array(repeating: Palette.banner, count: rows).flatMap(\.self)
    /// The dictation key's: strong enough under white in light and dark.
    static let launch = Array(repeating: Palette.launch, count: rows).flatMap(\.self)
    /// How it fades, top to bottom.
    static let fade = LinearGradient(
        stops: [(1, 0), (0.86, 0.35), (0.42, 0.66), (0.12, 0.86), (0, 1)].map {
            Gradient.Stop(color: .black.opacity($0.0), location: $0.1)
        }, startPoint: .top, endPoint: .bottom)
    /// How far through the scroll its title moves to the toolbar.
    static let titleMoves: CGFloat = 0.65
    /// The header is gone before the colours are.
    static let headerPace: CGFloat = 1.5
}
