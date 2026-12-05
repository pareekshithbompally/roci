import Foundation

/// What a model that can't run yet needs first (Rust decides); the picker words it and runs it where the app can.
public enum SetupStep: Sendable, Hashable {
    /// Its provider has no API key.
    case addApiKey(provider: String, title: String)
    /// A model on this device, not downloaded yet.
    case download(model: String, bytes: Int)
    /// Speech Recognition access, not granted yet.
    case allowSpeechRecognition
    /// Apple's speech model for the spoken language, not downloaded yet.
    case downloadSpeechLanguage
    /// Hex isn't running.
    case openHex
    /// Hex runs but has no speech model.
    case downloadInHex
    /// This Mac can't run it.
    case unavailable
}
