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
    /// How often the player tells its time while it plays, for the scrubber; the words have their own beats.
    private static let tick: TimeInterval = 0.25
    /// The one playing: another that starts stops it, so two are never heard at once.
    private static weak var sounding: AudioPlayback?
    /// Made for the first recording: a view that is redrawn makes a playback each time and keeps the first.
    @ObservationIgnored private lazy var player = AVPlayer()
    /// What `player` tells the time to; it needs each taken off before it goes.
    @ObservationIgnored private var observers: [Any] = []
    @ObservationIgnored private var ends: Task<Void, Never>?
    @ObservationIgnored private var url: URL?

    public init() {}

    isolated deinit { stopObserving() }

    /// It has started and isn't over, playing or paused.
    public var isUnderWay: Bool { isPlaying || (position > 0 && position < duration) }

    /// Plays `url` from now on (nil stops); the same one again changes nothing. `beats`: times `position` is told at
    /// exactly, as they are reached (its words').
    public func load(_ url: URL?, beats: [TimeInterval] = []) async {
        guard url != self.url else { return }
        self.url = url
        pause()
        stopObserving()
        position = 0
        duration = 0
        guard let url else {
            player.replaceCurrentItem(with: nil)
            return
        }
        let item = AVPlayerItem(url: url)
        player.replaceCurrentItem(with: item)
        observe(item, beats: beats)
        duration = (try? await item.asset.load(.duration).seconds).flatMap { $0.isFinite ? $0 : nil } ?? 0
    }

    public func toggle() {
        guard !isPlaying else { return pause() }
        if duration > 0, position >= duration { seek(to: 0) }
        start()
    }

    private func start() {
        if Self.sounding !== self { Self.sounding?.pause() }
        Self.sounding = self
        player.playImmediately(atRate: rate)
        isPlaying = true
    }

    /// Stops playing where it is (leaving the page).
    public func pause() {
        player.pause()
        isPlaying = false
    }

    /// Moves to `seconds` without changing whether it plays.
    public func seek(to seconds: TimeInterval) {
        position = min(max(seconds, 0), duration)
        player.seek(to: Self.time(position), toleranceBefore: .zero, toleranceAfter: .zero)
    }

    /// Plays from `seconds` (a transcript turn's time).
    public func play(from seconds: TimeInterval) {
        seek(to: seconds)
        start()
    }

    /// Moves back (negative) or forward by `seconds`.
    public func skip(by seconds: TimeInterval) {
        seek(to: position + seconds)
    }

    /// Follows `item`: where it is about every quarter second and at each beat, and its end, which stops it as a player
    /// does.
    private func observe(_ item: AVPlayerItem, beats: [TimeInterval]) {
        observers.append(
            player.addPeriodicTimeObserver(forInterval: Self.time(Self.tick), queue: .main) { [weak self] time in
                MainActor.assumeIsolated { self?.position = time.seconds }
            })
        if !beats.isEmpty {
            let times = beats.map { NSValue(time: Self.time($0)) }
            observers.append(
                player.addBoundaryTimeObserver(forTimes: times, queue: .main) { [weak self] in
                    MainActor.assumeIsolated { self?.readPosition() }
                })
        }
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

    /// Seconds as the player counts them, to the millisecond, as the voice's marks are.
    private static func time(_ seconds: TimeInterval) -> CMTime { CMTime(seconds: seconds, preferredTimescale: 1000) }

    private func readPosition() { position = player.currentTime().seconds }

    private func stopObserving() {
        for observer in observers { player.removeTimeObserver(observer) }
        observers = []
        ends?.cancel()
        ends = nil
    }
}
