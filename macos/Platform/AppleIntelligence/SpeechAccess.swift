import Client
import Foundation
import Speech

/// The Speech Recognition permission, which the Mac asks for; SpeechAnalyzer on an iPhone runs without it.
enum SpeechAccess {
    #if os(macOS)
        static var isAllowed: Bool { SFSpeechRecognizer.authorizationStatus() == .authorized }

        static var name: String {
            switch SFSpeechRecognizer.authorizationStatus() {
            case .authorized: "authorized"
            case .denied: "denied"
            case .restricted: "restricted"
            case .notDetermined: "not_determined"
            @unknown default: "not_determined"
            }
        }

        /// Asks only from the app bundle: macOS aborts a process that lacks the usage description.
        static func request(appName: String) async throws -> Bool {
            switch SFSpeechRecognizer.authorizationStatus() {
            case .authorized: return true
            case .denied, .restricted: return false
            default: break
            }
            guard Bundle.main.bundleURL.pathExtension == "app",
                Bundle.main.object(forInfoDictionaryKey: "NSSpeechRecognitionUsageDescription") != nil
            else {
                throw SpeechRecognizerError.unavailable(
                    "Speech Recognition can only be allowed from the \(appName) app.")
            }
            return await withCheckedContinuation { continuation in
                SFSpeechRecognizer.requestAuthorization { continuation.resume(returning: $0 == .authorized) }
            }
        }
    #else
        static let isAllowed = true
        static let name = "authorized"
        static func request(appName: String) async throws -> Bool { true }
    #endif
}
