import Client
import Foundation
import UI

/// What a reply says about itself while it waits and once it is done: what is loading, how long the provider has been
/// silent, how fast the model wrote.
enum ReplyWords {
    static func loading(_ stage: ModelLoad.Stage) -> String {
        switch stage {
        case .weights: String(localized: "Loading the model…")
        case .draft: String(localized: "Loading the draft model…")
        case .projector: String(localized: "Loading the vision model…")
        case .loaded: String(localized: "Reading the prompt…")
        }
    }

    /// "Waiting for Gemini…", then "Waiting for Gemini… · 12s" once a whole second has passed ("1m 5s" past a minute).
    static func waiting(for provider: String, since start: Date, at now: Date) -> String {
        let waiting =
            provider.isEmpty ? String(localized: "Waiting…") : String(localized: "Waiting for \(provider)…")
        let seconds = Int(now.timeIntervalSince(start))
        guard seconds >= 1 else { return waiting }
        let elapsed = Duration.seconds(seconds).formatted(.units(allowed: [.minutes, .seconds], width: .narrow))
        return waiting + MenuOption.factSeparator + elapsed
    }

    /// The answer's Save to Knowledge button, by how its save went, and a saved answer's title when it has no words.
    static let olderFailed = String(localized: "Earlier messages couldn't load.")
    static let saveToKnowledge = String(localized: "Save to Knowledge")
    static let savedToKnowledge = String(localized: "Saved to Knowledge")
    static let saveFailed = String(localized: "Couldn’t save it to Knowledge. Try again.")
    static let saveAudio = String(localized: "Save audio")
    static let savingAudio = String(localized: "Saving audio…")
    static let savedAudio = String(localized: "Saved to Gallery › Audio")
    static let saveAudioFailed = String(localized: "Couldn’t save the audio. Try again.")
    static let savedAnswer = String(localized: "Saved answer")

    /// Under a reply that spent its turn's tool calls.
    static let callLimitReached = String(localized: "Stopped at the tool call limit.")
    /// Under a reply cut off at the model's output limit.
    static let lengthLimitReached = String(localized: "Stopped at the model’s output limit.")
    static let continueLabel = String(localized: "Continue")
    /// What Continue sends: the next turn picks up where the capped one stopped, with a fresh limit.
    static let continueRequest = String(localized: "Continue looking into this.")

    /// The button for what the user can do about a failed reply; nil when the chat offers nothing for it.
    static func recoveryTitle(_ recovery: Recovery) -> String? {
        switch recovery {
        case .openSettings: String(localized: "Open Settings")
        case .retry: SharedCopy.tryAgain
        case .none, .downloadAgain, .allowKeychain: nil
        }
    }

    /// "45 tokens/s".
    static func speed(_ tokensPerSecond: Double) -> String {
        String(localized: "\(Int(tokensPerSecond.rounded())) tokens/s")
    }
}
