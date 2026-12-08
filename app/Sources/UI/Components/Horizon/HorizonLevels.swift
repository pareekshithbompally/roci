/// The newest loudness of each voice band, dBFS (low, mid, high), for a `HorizonView` to read on each frame it draws.
/// A plain reference, not observed: a new reading changes no SwiftUI state and redraws nothing by itself; the line's
/// timeline picks it up on its next frame. Empty is silence.
@MainActor
public final class HorizonLevels {
    public var bands: [Float]

    public init(_ bands: [Float] = []) {
        self.bands = bands
    }
}
