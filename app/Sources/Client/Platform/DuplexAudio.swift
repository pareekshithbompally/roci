/// Sound both ways in one engine for a voice conversation, so what Roci says is taken out of the microphone.
/// Called from the backend's threads; each call returns at once but `open` and `close`.
public protocol DuplexAudio: Sendable {
    /// Opens the speakers and the microphone; `listener` hears from them until `close`.
    func open(_ listener: DuplexListener) throws
    /// Plays mono `samples` after what is already queued, as `clip`.
    func play(clip: UInt64, samples: [Float], rate: UInt32) throws
    func pause()
    func resume()
    /// Drops what is playing and queued; the engine stays open.
    func clear()
    /// The clip playing and how many milliseconds of it have been heard; nil while nothing plays.
    func playhead() -> (clip: UInt64, atMs: UInt64)?
    /// While muted, the microphone gives silence, still in time.
    func setMuted(_ muted: Bool)
    func close()
}

/// What the audio engine tells the backend.
public struct DuplexListener: Sendable {
    /// 16 kHz mono samples from the microphone, echo removed.
    public let hear: @Sendable ([Float]) -> Void
    /// A clip has been played to its end.
    public let endClip: @Sendable (UInt64) -> Void
    /// The engine stopped and can't go on.
    public let fail: @Sendable (String) -> Void

    public init(
        hear: @escaping @Sendable ([Float]) -> Void, endClip: @escaping @Sendable (UInt64) -> Void,
        fail: @escaping @Sendable (String) -> Void
    ) {
        self.hear = hear
        self.endClip = endClip
        self.fail = fail
    }
}
