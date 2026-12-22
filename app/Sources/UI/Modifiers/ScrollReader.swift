import SwiftUI

extension View {
    /// On a scroll view: where it is, once each layout has settled. The one way the kit watches a scroll view.
    func onScrollSettled(_ action: @escaping @MainActor (ScrollGeometry) -> Void) -> some View {
        modifier(ScrollReader(action: action))
    }
}

/// `onScrollGeometryChange` drops a frame's third change, the last one as a lazy list finds its height; this reads it.
private struct ScrollReader: ViewModifier {
    let action: @MainActor (ScrollGeometry) -> Void
    @State private var latest = Latest()

    func body(content: Content) -> some View {
        content.onScrollGeometryChange(for: ScrollGeometry.self) { [latest] geometry in
            latest.geometry = geometry
            return geometry
        } action: { _, _ in
            Task { if let geometry = latest.geometry { action(geometry) } }
        }
    }

    /// The geometry last laid out, delivered or not; not observed, so writing it draws nothing.
    @MainActor private final class Latest {
        var geometry: ScrollGeometry?
    }
}

extension ScrollGeometry {
    /// The end shows, or nearly.
    var isAtEnd: Bool { visibleRect.maxY >= contentSize.height - Layout.atBottomTolerance }
}
