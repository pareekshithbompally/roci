import AVFAudio
import Client
import Foundation
import OSLog
import Speech
import os

/// One dictation the keyboard does by itself: its microphone's sound, written by Apple's speech model (docs/adr/0047).
@MainActor
final class KeyboardDictation {
    /// Why it can't, before anything was said.
    enum Refusal: Error { case microphone, memory, language, model, unavailable }

    /// Bytes to have left before starting: iOS ends a keyboard that passes its limit.
    private static let roomToLoad = 32 << 20
    private static let roomToStart = 24 << 20
    /// How long Apple's model may take to be ready, and to write the last words.
    private static let modelLimit = Duration.seconds(4)
    private static let lastWordsLimit = Duration.seconds(8)
    private static let log = Logger(subsystem: Bundle.main.bundleIdentifier ?? "", category: "dictation")
    /// Gets Apple's model for these languages: once for the process, again after a failure.
    private static var getting: (languages: [String], task: Task<String, any Error>)?

    private let languages: [String]
    private let microphone = KeyboardMicrophone.shared
    private var live: LiveTranscription?
    /// What was said before the model was ready.
    private var early: [[Float]] = []
    private var refusal: Refusal?
    private var isFinished = false
    private var isCancelled = false
    /// Ends once the model is ready, or won't be.
    private let opened = AsyncStream.makeStream(of: Void.self)

    /// `languages`: those spoken, the first being written; none: the iPhone's own.
    init(languages: [String]) {
        self.languages = languages
    }

    static var hasRoom: Bool {
        let left = os_proc_available_memory()
        // 0: iOS sets no limit here.
        return left == 0 || left >= (KeyboardMicrophone.shared.isReady ? roomToStart : roomToLoad)
    }

    /// Gets the model ahead of the first dictation.
    static func prepare(languages: [String]) { _ = getModel(languages) }

    /// Listens until `finish`, then gives all the words; `onSound`: the words so far and the voice's loudness.
    func write(onSound: (LiveText, [Float]) -> Void) async throws -> String {
        guard AVAudioApplication.shared.recordPermission != .denied else { throw Refusal.microphone }
        guard Self.hasRoom else { throw Refusal.memory }
        let interrupted = AVAudioSession.sharedInstance().isOtherAudioPlaying
        defer { if interrupted { Self.resumeOtherAudio() } }
        Task { await openLive() }
        let giveUp = Task {
            try await Task.sleep(for: Self.modelLimit)
            if live == nil { refuse(.model) }
        }
        defer { giveUp.cancel() }
        let hasHeard = try await listen(onSound)
        if hasHeard, !isCancelled { for await _ in opened.stream {} }
        if isCancelled || refusal != nil || !hasHeard {
            // The model may be ready yet: it has nothing to write.
            isCancelled = true
            live?.cancel()
        }
        if let refusal { throw refusal }
        // It ended by itself before any sound: something else has the microphone.
        if !hasHeard, !isFinished { throw Refusal.unavailable }
        guard !isCancelled, let live else { return "" }
        return await Self.finish(live)
    }

    /// Done: the words are finished from what was heard.
    func finish() {
        isFinished = true
        microphone.close()
    }

    /// What `write` gives is of no more use.
    func cancel() {
        (isFinished, isCancelled) = (true, true)
        microphone.close()
    }

    // MARK: Listening

    /// False when it ended before any sound.
    private func listen(_ onSound: (LiveText, [Float]) -> Void) async throws -> Bool {
        let start = ContinuousClock.now
        var hasHeard = false
        do {
            for try await sound in microphone.listen() {
                if !hasHeard {
                    let left = os_proc_available_memory() >> 20
                    Self.log.notice("first sound after \(start.duration(to: .now)), \(left) MB left")
                }
                hasHeard = true
                if let live { try live.feed(sound.samples) } else { early.append(sound.samples) }
                onSound(live?.text() ?? LiveText(committed: "", tentative: ""), sound.bands)
            }
        } catch {
            microphone.close()
            live?.cancel()
            Self.log.error("listening failed: \(error)")
            throw error as? KeyboardMicrophone.Failure == .notAllowed ? Refusal.microphone : Refusal.unavailable
        }
        return hasHeard
    }

    private func refuse(_ reason: Refusal) {
        refusal = reason
        opened.continuation.finish()
        microphone.close()
    }

    // MARK: Apple's model

    private func openLive() async {
        do {
            let language = try await Self.getModel(languages).value
            // One for each dictation: a transcriber gives nothing more once its session has ended.
            guard let transcriber = await SpeechTranscriber.find(language: language, reporting: [.volatileResults])
            else { throw Refusal.language }
            let started = try await LiveTranscription.start(transcriber: transcriber, language: language)
            guard !isCancelled, refusal == nil else { return started.cancel() }
            for samples in early { try started.feed(samples) }
            early = []
            live = started
            opened.continuation.finish()
        } catch {
            // The microphone may be another dictation's by now.
            guard !isCancelled, refusal == nil else { return }
            Self.log.error("Apple's speech model isn't ready: \(error)")
            Self.getting = nil
            refuse(error as? Refusal ?? .model)
        }
    }

    /// The language it writes, its model here.
    private static func getModel(_ languages: [String]) -> Task<String, any Error> {
        if let getting, getting.languages == languages { return getting.task }
        let task = Task { () async throws -> String in
            guard let language = await findLanguage(languages),
                let transcriber = await SpeechTranscriber.find(language: language, reporting: [.volatileResults])
            else { throw Refusal.language }
            if await !transcriber.isInstalled { try await transcriber.install() }
            return language
        }
        getting = (languages, task)
        return task
    }

    /// Apple's model must know every language told, or the app's own model writes better; untold, the first it knows.
    private static func findLanguage(_ languages: [String]) async -> String? {
        guard SpeechTranscriber.isAvailable else { return nil }
        var known: [String] = []
        for language in languages.isEmpty ? Locale.preferredLanguages : languages {
            if await SpeechTranscriber.find(language: language) != nil {
                known.append(language)
            } else if !languages.isEmpty {
                return nil
            }
        }
        return known.first
    }

    /// All of the words; those written so far when the model never finishes.
    private static func finish(_ live: LiveTranscription) async -> String {
        let giveUp = Task {
            try await Task.sleep(for: lastWordsLimit)
            live.cancel()
        }
        defer { giveUp.cancel() }
        do {
            return try await live.finish()
        } catch {
            log.error("the last words didn't come: \(error)")
            let heard = live.text()
            return heard.committed + heard.tentative
        }
    }

    /// Listening paused another app's sound: iOS tells that app to go on once a session of ours ends.
    private static func resumeOtherAudio() {
        Task.detached {
            let session = AVAudioSession.sharedInstance()
            try? session.setCategory(.playback, options: .mixWithOthers)
            try? session.setActive(true)
            try? session.setActive(false, options: .notifyOthersOnDeactivation)
        }
    }
}
