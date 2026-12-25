import AVFAudio
import Foundation

/// Converts audio the backend can't read (it decodes WAV only) to 16-bit PCM WAV, keeping its rate and channels.
package enum WAVConverter {
    /// The recordings an import also takes, converted first (formats AVFoundation reads).
    package static let convertibleExtensions = ["mp3", "m4a", "aac", "flac", "caf", "aif", "aiff"]

    /// Whether `url` already is WAV.
    package static func isWAV(_ url: URL) -> Bool {
        ["wav", "wave"].contains(url.pathExtension.lowercased())
    }

    /// `source` as a WAV in the temporary folder, for the caller to remove; throws when AVFoundation can't read it.
    package static func convertToTemporaryWAV(_ source: URL) throws -> URL {
        let destination = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).wav")
        try convert(source, to: destination)
        return destination
    }

    /// Writes `source` as WAV to `destination`, reading and writing in chunks.
    private static func convert(_ source: URL, to destination: URL) throws {
        let input = try AVAudioFile(forReading: source)
        let format = input.processingFormat
        let settings: [String: Any] = [
            AVFormatIDKey: kAudioFormatLinearPCM,
            AVSampleRateKey: format.sampleRate,
            AVNumberOfChannelsKey: format.channelCount,
            AVLinearPCMBitDepthKey: 16,
            AVLinearPCMIsFloatKey: false,
            AVLinearPCMIsBigEndianKey: false,
        ]
        let output = try AVAudioFile(
            forWriting: destination, settings: settings, commonFormat: format.commonFormat,
            interleaved: format.isInterleaved)
        guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 1 << 16) else {
            throw CocoaError(.fileReadUnknown)
        }
        while input.framePosition < input.length {
            try input.read(into: buffer)
            guard buffer.frameLength > 0 else { break }
            try output.write(from: buffer)
        }
    }
}
