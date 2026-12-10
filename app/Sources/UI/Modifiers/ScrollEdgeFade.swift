import SwiftUI

extension View {
    /// The system's soft scroll edge: content blurs out where it scrolls under a bar or edge (docs/design-system.md §7).
    public func scrollEdgeFade() -> some View {
        scrollEdgeEffectStyle(.soft, for: .vertical)
    }
}
