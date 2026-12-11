import SwiftUI

extension View {
    /// Under an overlay that takes the window (the search palette): no hover, clicks or VoiceOver reach this.
    public func inert(_ isInert: Bool) -> some View {
        allowsHitTesting(!isInert).accessibilityHidden(isInert)
    }
}
