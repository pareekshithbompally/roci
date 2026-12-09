import AVFoundation
import Observation

/// Plays one recording for a player bar: play or pause, where it is, how long it is, and seeking (a transcript's time).
@Observable @MainActor
public final class AudioPlayback {
    public private(set) var isPlaying = false
    /// Where playback is, in seconds.
    public private(set) var position: TimeInterval = 0
    /// How long the recording is, in seconds; 0 until it is read.
    public private(set) var duration: TimeInterval = 0
    /// Playback speed: 1, 1.25, 1.5 or 2.
    public var rate: Float = 1 {
        didSet { if isPlaying { player.rate = rate } }
    }
    /// The speeds the player offers.
    public static let rates: [Float] = [1, 1.25, 1.5, 2]
    /// How far the skip buttons move, in seconds.
    public static let skip: TimeInterval = 15
    private let player = AVPlayer()
    private var ticks: Any?
    private var ends: Task<Void, Never>?
    private var url: URL?

    public init() {}

    /// Plays `url` from now on (nil stops); the same one again changes nothing.
    public func load(_ url: URL?) async {
        guard url != self.url else { return }
        self.url = url
        player.pause()
        isPlaying = false
        position = 0
        duration = 0
        guard let url else {
            player.replaceCurrentItem(with: nil)
            return
        }
        let item = AVPlayerItem(url: url)
        player.replaceCurrentItem(with: item)
        observe(item)
        duration = (try? await item.asset.load(.duration).seconds).flatMap { $0.isFinite ? $0 : nil } ?? 0
    }

    public func toggle() {
        if isPlaying {
            player.pause()
        } else {
            if duration > 0, position >= duration { seek(to: 0) }
            player.playImmediately(atRate: rate)
        }
        isPlaying.toggle()
    }

    /// Stops playing where it is (leaving the page).
    public func pause() {
        player.pause()
        isPlaying = false
    }

    /// Moves to `seconds` without changing whether it plays.
    public func seek(to seconds: TimeInterval) {
        position = min(max(seconds, 0), duration)
        player.seek(
            to: CMTime(seconds: position, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
    }

    /// Plays from `seconds` (a transcript turn's time).
    public func play(from seconds: TimeInterval) {
        seek(to: seconds)
        player.playImmediately(atRate: rate)
        isPlaying = true
    }

    /// Moves back (negative) or forward by `seconds`.
    public func skip(by seconds: TimeInterval) {
        seek(to: position + seconds)
    }

    /// Follows `item`: where it is about every quarter second, and its end, which stops it as a player does.
    private func observe(_ item: AVPlayerItem) {
        if let ticks { player.removeTimeObserver(ticks) }
        let interval = CMTime(seconds: 0.25, preferredTimescale: 600)
        ticks = player.addPeriodicTimeObserver(forInterval: interval, queue: .main) { [weak self] time in
            MainActor.assumeIsolated { self?.position = time.seconds }
        }
        ends?.cancel()
        ends = Task { [weak self] in
            for await _ in NotificationCenter.default.notifications(
                named: AVPlayerItem.didPlayToEndTimeNotification, object: item)
            {
                guard let self else { return }
                self.isPlaying = false
                self.position = self.duration
            }
        }
    }
}
