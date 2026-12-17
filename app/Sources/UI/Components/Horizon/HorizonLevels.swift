/// The newest loudness of each voice band, dBFS (low, mid, high), for a `HorizonView` to read on each frame it draws.
@MainActor
public final class HorizonLevels {
    public var bands: [Float]

    public init(_ bands: [Float] = []) {
        self.bands = bands
    }
}
