import AVFAudio
import Client
import Foundation
import Speech
import Synchronization

/// Apple's on-device speech recognition through SpeechAnalyzer: status, access, language models, file transcription
/// and several live streams at once (you and the call). Runs off the main actor (ADR 0020).
final class AnalyzerSpeechRecognizer: SpeechRecognizer {
    private let appName: String
    private let streams = Mutex<[UInt32: LiveTranscription]>([:])

    init(appName: String) {
        self.appName = appName
    }

    func status(language: String) async throws -> AppleSpeechStatus {
        guard SpeechTranscriber.isAvailable else {
            return AppleSpeechStatus(
                available: false, authorization: Self.authorizationName(), installed: false, languages: [])
        }
        let installed = await installedTranscriber(language) != nil
        let languages = await SpeechTranscriber.supportedLocales.map { $0.identifier(.bcp47) }
        return AppleSpeechStatus(
            available: true, authorization: Self.authorizationName(), installed: installed, languages: languages)
    }

    /// Asks only from the app bundle: macOS aborts a process that lacks the usage description.
    func requestAccess() async throws -> Bool {
        switch SFSpeechRecognizer.authorizationStatus() {
        case .authorized: return true
        case .denied, .restricted: return false
        default: break
        }
        guard Bundle.main.bundleURL.pathExtension == "app",
            Bundle.main.object(forInfoDictionaryKey: "NSSpeechRecognitionUsageDescription") != nil
        else {
            throw SpeechRecognizerError.unavailable("Speech Recognition can only be allowed from the \(appName) app.")
        }
        return await withCheckedContinuation { continuation in
            SFSpeechRecognizer.requestAuthorization { continuation.resume(returning: $0 == .authorized) }
        }
    }

    func prepareLanguage(_ language: String) async throws {
        let transcriber = try await transcriber(for: language)
        if let request = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) {
            try await request.downloadAndInstall()
        }
    }

    func transcribeFile(path: String, language: String) async throws -> Timed {
        let transcriber = try await readyTranscriber(language)
        let audio = try AVAudioFile(forReading: URL(filePath: path))
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        async let segments: [TimedText] = transcriber.results.reduce(into: []) { list, result in
            let text = String(result.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { return }
            list.append(TimedText(text: text, start: result.range.start.seconds, end: result.range.end.seconds))
        }
        if let last = try await analyzer.analyzeSequence(from: audio) {
            try await analyzer.finalizeAndFinish(through: last)
        } else {
            try await analyzer.finalizeAndFinishThroughEndOfInput()
        }
        return Timed(segments: try await segments, words: [])
    }

    func startLive(streamId: UInt32, language: String) async throws {
        let transcriber = try await readyTranscriber(language, reporting: [.volatileResults])
        let live = try await LiveTranscription.start(transcriber: transcriber, language: language)
        streams.withLock { $0.updateValue(live, forKey: streamId) }?.cancel()
    }

    func feedLive(streamId: UInt32, pcm: [Float]) async throws -> LiveText {
        let live = try stream(streamId)
        try live.feed(pcm)
        return live.text()
    }

    func finishLive(streamId: UInt32) async throws -> String {
        guard let live = streams.withLock({ $0.removeValue(forKey: streamId) }) else {
            throw SpeechRecognizerError.failed("No live Apple speech stream \(streamId).")
        }
        return try await live.finish()
    }

    func cancelLive(streamId: UInt32) {
        streams.withLock { $0.removeValue(forKey: streamId) }?.cancel()
    }

    private func stream(_ id: UInt32) throws -> LiveTranscription {
        guard let live = streams.withLock({ $0[id] }) else {
            throw SpeechRecognizerError.failed("No live Apple speech stream \(id).")
        }
        return live
    }

    /// `reporting: [.volatileResults]` also reports the words still being revised (live streams).
    private func transcriber(
        for language: String, reporting: Set<SpeechTranscriber.ReportingOption> = []
    ) async throws -> SpeechTranscriber {
        guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale(identifier: language)) else {
            throw SpeechRecognizerError.unsupportedLanguage
        }
        return SpeechTranscriber(
            locale: locale, transcriptionOptions: [], reportingOptions: reporting, attributeOptions: [.audioTimeRange])
    }

    private func installedTranscriber(
        _ language: String, reporting: Set<SpeechTranscriber.ReportingOption> = []
    ) async -> SpeechTranscriber? {
        guard let transcriber = try? await transcriber(for: language, reporting: reporting) else { return nil }
        return await AssetInventory.status(forModules: [transcriber]) == .installed ? transcriber : nil
    }

    /// A transcriber that can run now: Speech Recognition allowed and the language's model downloaded.
    private func readyTranscriber(
        _ language: String, reporting: Set<SpeechTranscriber.ReportingOption> = []
    ) async throws -> SpeechTranscriber {
        guard SFSpeechRecognizer.authorizationStatus() == .authorized else { throw SpeechRecognizerError.notAuthorized }
        guard let transcriber = await installedTranscriber(language, reporting: reporting) else {
            throw SpeechRecognizerError.modelNotReady
        }
        return transcriber
    }

    private static func authorizationName() -> String {
        switch SFSpeechRecognizer.authorizationStatus() {
        case .authorized: "authorized"
        case .denied: "denied"
        case .restricted: "restricted"
        case .notDetermined: "not_determined"
        @unknown default: "not_determined"
        }
    }
}
