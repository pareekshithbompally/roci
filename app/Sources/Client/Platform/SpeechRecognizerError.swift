public enum SpeechRecognizerError: Error, Sendable, Hashable {
    case unavailable(String)
    case timeout
    case notAuthorized
    case modelNotReady
    case unsupportedLanguage
    case failed(String)
}
