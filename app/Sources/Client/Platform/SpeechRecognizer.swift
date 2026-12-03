/// Apple's on-device speech recognition (SpeechAnalyzer), implemented by the Mac app. Throws
/// `SpeechRecognizerError`.
public protocol SpeechRecognizer: AnyObject, Sendable {
    func status(language: String) async throws -> AppleSpeechStatus
    func requestAccess() async throws -> Bool
    /// Downloads the language's model when it isn't installed.
    func prepareLanguage(_ language: String) async throws
    func transcribeFile(path: String, language: String) async throws -> Timed
    func startLive(streamId: UInt32, language: String) async throws
    /// Feeds 16 kHz mono samples; returns the text so far.
    func feedLive(streamId: UInt32, pcm: [Float]) async throws -> LiveText
    func finishLive(streamId: UInt32) async throws -> String
    func cancelLive(streamId: UInt32)
}
