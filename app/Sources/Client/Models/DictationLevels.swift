/// A dictation's voice bands, dBFS: the newest reading, about 60 a second while it records (`dictationLevels()`).
public struct DictationLevels: Sendable, Hashable {
    public var id: String
    public var low: Float
    public var middle: Float
    public var high: Float

    public init(id: String, low: Float, middle: Float, high: Float) {
        self.id = id
        self.low = low
        self.middle = middle
        self.high = high
    }
}
