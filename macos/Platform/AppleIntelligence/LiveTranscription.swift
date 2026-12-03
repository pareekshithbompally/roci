import AVFAudio
import Client
import Foundation
import Speech

/// One live stream: its own analyzer, fed 16 kHz mono f32, its results gathered as they arrive.
final class LiveTranscription: @unchecked Sendable {
    private static let fedFormat = AVAudioFormat(
        commonFormat: .pcmFormatFloat32, sampleRate: 16_000, channels: 1, interleaved: false)
    private let lock = NSLock()
    private let analyzer: SpeechAnalyzer
    private let input: AsyncStream<AnalyzerInput>.Continuation
    /// To the analyzer's format; nil when it takes the fed audio as is.
    private let converter: AVAudioConverter?
    private let fed: AVAudioFormat
    private var results: Task<Void, any Error>?
    private var settled: [String] = []
    private var revising = ""

    private init(
        analyzer: SpeechAnalyzer, input: AsyncStream<AnalyzerInput>.Continuation, fed: AVAudioFormat,
        format: AVAudioFormat
    ) {
        self.analyzer = analyzer
        self.input = input
        self.fed = fed
        converter = format == fed ? nil : AVAudioConverter(from: fed, to: format)
    }

    static func start(transcriber: SpeechTranscriber, language: String) async throws -> LiveTranscription {
        guard let fed = fedFormat,
            let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber])
        else {
            throw SpeechRecognizerError.failed("Apple speech has no audio format for \(language).")
        }
        let (sequence, input) = AsyncStream.makeStream(of: AnalyzerInput.self)
        let live = LiveTranscription(
            analyzer: SpeechAnalyzer(modules: [transcriber]), input: input, fed: fed, format: format)
        live.results = Task {
            for try await result in transcriber.results { live.take(result) }
        }
        try await live.analyzer.start(inputSequence: sequence)
        return live
    }

    func feed(_ samples: [Float]) throws {
        guard !samples.isEmpty else { return }
        let frames = AVAudioFrameCount(samples.count)
        guard let pcm = AVAudioPCMBuffer(pcmFormat: fed, frameCapacity: frames), let channel = pcm.floatChannelData
        else {
            throw SpeechRecognizerError.failed("Couldn't hold \(frames) audio frames.")
        }
        pcm.frameLength = frames
        samples.withUnsafeBufferPointer { source in
            guard let base = source.baseAddress else { return }
            channel[0].update(from: base, count: samples.count)
        }
        input.yield(AnalyzerInput(buffer: try converted(pcm)))
    }

    /// The settled words, then the ones still being revised.
    func text() -> LiveText {
        lock.withLock {
            let committed = settled.joined(separator: " ")
            let tentative = committed.isEmpty || revising.isEmpty ? revising : " " + revising
            return LiveText(committed: committed, tentative: tentative)
        }
    }

    /// No more audio: waits for the last results, then everything heard.
    func finish() async throws -> String {
        input.finish()
        try await analyzer.finalizeAndFinishThroughEndOfInput()
        try await results?.value
        return lock.withLock { (settled + [revising]).filter { !$0.isEmpty }.joined(separator: " ") }
    }

    func cancel() {
        input.finish()
        results?.cancel()
        let analyzer = analyzer
        Task { await analyzer.cancelAndFinishNow() }
    }

    private func take(_ result: SpeechTranscriber.Result) {
        let text = String(result.text.characters).trimmingCharacters(in: .whitespacesAndNewlines)
        lock.withLock {
            guard result.isFinal else {
                revising = text
                return
            }
            if !text.isEmpty { settled.append(text) }
            revising = ""
        }
    }

    private func converted(_ pcm: AVAudioPCMBuffer) throws -> AVAudioPCMBuffer {
        guard let converter else { return pcm }
        let ratio = converter.outputFormat.sampleRate / converter.inputFormat.sampleRate
        let capacity = AVAudioFrameCount((Double(pcm.frameLength) * ratio).rounded(.up))
        guard let out = AVAudioPCMBuffer(pcmFormat: converter.outputFormat, frameCapacity: capacity) else {
            throw SpeechRecognizerError.failed("Couldn't hold \(capacity) converted audio frames.")
        }
        var supplied = false
        var failure: NSError?
        converter.convert(to: out, error: &failure) { _, status in
            status.pointee = supplied ? .noDataNow : .haveData
            defer { supplied = true }
            return supplied ? nil : pcm
        }
        if let failure { throw failure }
        return out
    }
}
