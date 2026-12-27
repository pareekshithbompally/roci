import AVFAudio
import Client

/// `DuplexAudio` on one `AVAudioEngine` with Apple's voice processing, which takes Roci's voice out of the microphone.
/// Everything it holds is touched only on `queue`.
final class VoiceProcessingAudio: DuplexAudio, @unchecked Sendable {
    /// A clip in the player's queue.
    private struct Clip {
        let id: UInt64
        let sound: AVAudioPCMBuffer
        /// Frames of it already played before the player last started over.
        var played: AVAudioFramePosition = 0
        /// Where it starts on the player's own clock.
        var start: AVAudioFramePosition = 0
        var end: AVAudioFramePosition { start + AVAudioFramePosition(sound.frameLength) - played }
    }

    /// What the speech models hear.
    private static let heardRate = 16_000.0
    private static let tapFrames: AVAudioFrameCount = 1024
    /// The microphone comes up over this long: the first moments of echo removal are rough.
    private static let rampSeconds = 0.2

    private let queue = DispatchQueue(label: "voice-conversation-audio", qos: .userInteractive)
    private var engine: AVAudioEngine?
    private var player = AVAudioPlayerNode()
    /// What clips are played in, whatever rate their voice has.
    private let playing = AVAudioFormat(standardFormatWithSampleRate: 48_000, channels: 1)
    private let heard = AVAudioFormat(standardFormatWithSampleRate: heardRate, channels: 1)
    private var microphone: AVAudioConverter?
    private var listener: DuplexListener?
    private var observers: [any NSObjectProtocol] = []
    private var clips: [Clip] = []
    /// Counts the player's fresh starts.
    private var run = 0
    /// Where the player last was on its own clock, for when it is paused or macOS has stopped it.
    private var lastFrame: AVAudioFramePosition = 0
    private var isPaused = false
    private var isMuted = false
    /// Frames of the microphone heard since it opened, for its ramp.
    private var heardFrames = 0

    func open(_ listener: DuplexListener) throws {
        try queue.sync {
            shut()
            let engine = AVAudioEngine()
            self.engine = engine
            self.listener = listener
            do {
                try engine.inputNode.setVoiceProcessingEnabled(true)
                // The least macOS offers: other apps' sound stays as near its own loudness as it can.
                engine.inputNode.voiceProcessingOtherAudioDuckingConfiguration = .init(
                    enableAdvancedDucking: false, duckingLevel: .min)
                player = AVAudioPlayerNode()
                engine.attach(player)
                try start(engine)
            } catch {
                shut()
                throw PlatformFailure.unavailable("the microphone didn't open: \(error.localizedDescription)")
            }
            observe(.AVAudioEngineConfigurationChange, of: engine) { $0.restart() }
            #if os(iOS)
                // A call, Siri or an alarm takes the sound: the conversation doesn't come back by itself.
                observe(AVAudioSession.interruptionNotification, when: Self.hasBegun) {
                    $0.giveUp("another app took the sound")
                }
                observe(AVAudioSession.mediaServicesWereResetNotification) { $0.giveUp("iOS restarted its sound") }
            #endif
        }
    }

    func play(clip: UInt64, samples: [Float], rate: UInt32) throws {
        try queue.sync {
            guard let engine else { throw PlatformFailure.unavailable("the voice conversation is over") }
            guard let sound = Self.sound(samples, rate: Double(rate), in: playing) else {
                throw PlatformFailure.failed("a clip at \(rate) Hz couldn't be played")
            }
            schedule(Clip(id: clip, sound: sound))
            // A paused player stays paused, and one whose engine macOS stopped waits for `restart`: the clip waits too.
            if !isPaused, engine.isRunning, !player.isPlaying { player.play() }
        }
    }

    func pause() {
        queue.sync {
            isPaused = true
            lastFrame = playedFrame ?? lastFrame
            player.pause()
        }
    }

    func resume() {
        queue.sync {
            isPaused = false
            if !clips.isEmpty, engine?.isRunning == true { player.play() }
        }
    }

    func clear() {
        queue.sync { stopPlayer() }
    }

    func playhead() -> (clip: UInt64, atMs: UInt64)? {
        queue.sync {
            guard let frame = playedFrame, let clip = clips.last(where: { $0.start <= frame }) else { return nil }
            let rate = clip.sound.format.sampleRate
            // What the player has given out is heard a moment later.
            let latency = (engine?.outputNode.presentationLatency ?? 0) * rate
            let at = Double(min(frame, clip.end) - clip.start + clip.played) - latency
            return (clip.id, UInt64(max(at, 0) / rate * 1000))
        }
    }

    func setMuted(_ muted: Bool) {
        queue.sync { isMuted = muted }
    }

    func close() {
        queue.sync { shut() }
    }

    // MARK: The engine, on `queue`

    private func start(_ engine: AVAudioEngine) throws {
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        guard format.sampleRate > 0, let heard,
            let mono = AVAudioFormat(standardFormatWithSampleRate: format.sampleRate, channels: 1)
        else { throw PlatformFailure.unavailable("there is no microphone") }
        microphone = AVAudioConverter(from: mono, to: heard)
        input.removeTap(onBus: 0)
        input.installTap(onBus: 0, bufferSize: Self.tapFrames, format: format) { [weak self] buffer, _ in
            // The first channel is the voice; the others are the microphones it was made from.
            guard let channel = buffer.floatChannelData?[0] else { return }
            let stride = buffer.stride
            let samples = (0..<Int(buffer.frameLength)).map { channel[$0 * stride] }
            self?.queue.async { [weak self] in self?.take(samples, in: mono) }
        }
        engine.connect(player, to: engine.mainMixerNode, format: playing)
        engine.prepare()
        try engine.start()
    }

    /// The devices changed (headphones in, a rate changed) and macOS stopped the engine: it goes on from where it was.
    private func restart() {
        guard let engine, !engine.isRunning else { return }
        let waiting = remainingClips
        stopPlayer()
        do {
            try start(engine)
            waiting.forEach(schedule)
            if !isPaused, !clips.isEmpty { player.play() }
        } catch {
            giveUp("the audio devices changed: \(error.localizedDescription)")
        }
    }

    private func giveUp(_ reason: String) {
        let listener = listener
        shut()
        listener?.fail(reason)
    }

    #if os(iOS)
        /// The end of an interruption comes too, maybe once another conversation is open.
        @Sendable private static func hasBegun(_ interruption: Notification) -> Bool {
            let type = interruption.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
            return type == AVAudioSession.InterruptionType.began.rawValue
        }
    #endif

    private func observe(
        _ name: Notification.Name, of object: AVAudioEngine? = nil,
        when matters: @escaping @Sendable (Notification) -> Bool = { _ in true },
        _ react: @escaping @Sendable (VoiceProcessingAudio) -> Void
    ) {
        let observer = NotificationCenter.default.addObserver(forName: name, object: object, queue: nil) {
            [weak self] notification in
            guard matters(notification) else { return }
            self?.queue.async { [weak self] in if let self { react(self) } }
        }
        observers.append(observer)
    }

    private func shut() {
        for observer in observers { NotificationCenter.default.removeObserver(observer) }
        observers = []
        if let engine {
            engine.inputNode.removeTap(onBus: 0)
            stopPlayer()
            engine.stop()
        }
        engine = nil
        microphone = nil
        listener = nil
        isPaused = false
        isMuted = false
        heardFrames = 0
    }

    // MARK: Playing, on `queue`

    /// Where the player is on its own clock; nil while it isn't playing.
    private var playedFrame: AVAudioFramePosition? {
        guard player.isPlaying, let now = player.lastRenderTime, let time = player.playerTime(forNodeTime: now) else {
            return nil
        }
        return max(time.sampleTime, 0)
    }

    /// The queue as it is now, its first clip less what has been played.
    private var remainingClips: [Clip] {
        guard let first = clips.first else { return [] }
        let frame = playedFrame ?? lastFrame
        var rest = clips
        rest[0].played += min(max(frame - first.start, 0), AVAudioFramePosition(first.sound.frameLength) - first.played)
        return rest
    }

    private func schedule(_ clip: Clip) {
        var clip = clip
        guard let sound = clip.sound.dropping(clip.played) else { return end(clip.id) }
        clip.start = max(clips.last?.end ?? 0, playedFrame ?? lastFrame)
        clips.append(clip)
        let id = clip.id
        let run = run
        player.scheduleBuffer(sound, completionCallbackType: .dataPlayedBack) { [weak self] _ in
            // Stopping the player reports its clips as played too: those are from an earlier run.
            self?.queue.async { [weak self] in if self?.run == run { self?.end(id) } }
        }
    }

    /// Empties the player: its clock starts over.
    private func stopPlayer() {
        run += 1
        clips = []
        lastFrame = 0
        player.stop()
    }

    private func end(_ id: UInt64) {
        clips.removeAll { $0.id == id }
        listener?.endClip(id)
    }

    // MARK: Hearing, on `queue`

    private func take(_ samples: [Float], in format: AVAudioFormat) {
        guard let microphone, let listener, microphone.inputFormat == format else { return }
        lastFrame = playedFrame ?? lastFrame
        guard let sound = Self.buffer(samples, in: format), let converted = Self.convert(sound, by: microphone) else {
            return
        }
        listener.hear(isMuted ? [Float](repeating: 0, count: converted.count) : ramped(converted))
    }

    private func ramped(_ samples: [Float]) -> [Float] {
        let ramp = Int(Self.rampSeconds * Self.heardRate)
        defer { heardFrames += samples.count }
        guard heardFrames < ramp else { return samples }
        return samples.enumerated().map { $1 * min(Float(heardFrames + $0) / Float(ramp), 1) }
    }

    // MARK: Samples

    /// `samples` in `format`, whatever rate they come at.
    private static func sound(_ samples: [Float], rate: Double, in format: AVAudioFormat?) -> AVAudioPCMBuffer? {
        guard let format, let own = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1),
            let buffer = buffer(samples, in: own)
        else { return nil }
        if own == format { return buffer }
        return AVAudioConverter(from: own, to: format).flatMap { converter in
            convert(buffer, by: converter, isWhole: true).flatMap { Self.buffer($0, in: format) }
        }
    }

    private static func buffer(_ samples: [Float], in format: AVAudioFormat) -> AVAudioPCMBuffer? {
        guard !samples.isEmpty,
            let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)),
            let channel = buffer.floatChannelData?[0]
        else { return nil }
        buffer.frameLength = AVAudioFrameCount(samples.count)
        channel.update(from: samples, count: samples.count)
        return buffer
    }

    /// `isWhole`: nothing follows it, so the converter gives out its tail too.
    private static func convert(
        _ buffer: AVAudioPCMBuffer, by converter: AVAudioConverter, isWhole: Bool = false
    ) -> [Float]? {
        let share = converter.outputFormat.sampleRate / converter.inputFormat.sampleRate
        let room = AVAudioFrameCount((Double(buffer.frameLength) * share).rounded(.up)) + tapFrames
        guard let output = AVAudioPCMBuffer(pcmFormat: converter.outputFormat, frameCapacity: room) else { return nil }
        nonisolated(unsafe) var waiting: AVAudioPCMBuffer? = buffer
        var error: NSError?
        converter.convert(to: output, error: &error) { _, status in
            defer { waiting = nil }
            status.pointee = waiting != nil ? .haveData : isWhole ? .endOfStream : .noDataNow
            return waiting
        }
        guard error == nil, output.frameLength > 0, let channel = output.floatChannelData?[0] else { return nil }
        return Array(UnsafeBufferPointer(start: channel, count: Int(output.frameLength)))
    }
}

extension AVAudioPCMBuffer {
    /// The mono sound after its first `frames`; nil when nothing is left.
    fileprivate func dropping(_ frames: AVAudioFramePosition) -> AVAudioPCMBuffer? {
        guard frames > 0 else { return self }
        let count = Int(frameLength) - Int(frames)
        guard count > 0, let from = floatChannelData?[0],
            let rest = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(count)),
            let to = rest.floatChannelData?[0]
        else { return nil }
        rest.frameLength = AVAudioFrameCount(count)
        to.update(from: from + Int(frames), count: count)
        return rest
    }
}
