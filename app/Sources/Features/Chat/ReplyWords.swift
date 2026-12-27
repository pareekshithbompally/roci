import Client
import Foundation
import UI

/// What a reply says about itself while it waits and once it is done.
enum ReplyWords {
    static func loading(_ stage: ModelLoad.Stage) -> String {
        switch stage {
        case .weights: String(localized: "Loading the model…")
        case .draft: String(localized: "Loading the draft model…")
        case .projector: String(localized: "Loading the vision model…")
        case .loaded: String(localized: "Reading the prompt…")
        }
    }

    /// "Waiting for Gemini…".
    static func waiting(for provider: String) -> String {
        provider.isEmpty ? String(localized: "Waiting…") : String(localized: "Waiting for \(provider)…")
    }

    /// "Now using GPT-4.1".
    static func nowUsing(_ model: String) -> String { String(localized: "Now using \(model)") }

    /// "12s" once a whole second has passed ("1m 5s" past a minute).
    static func elapsed(since start: Date, at now: Date) -> String? {
        let seconds = Int(now.timeIntervalSince(start))
        guard seconds >= 1 else { return nil }
        return Duration.seconds(seconds).formatted(.units(allowed: [.minutes, .seconds], width: .narrow))
    }

    static let olderFailed = String(localized: "Earlier messages couldn't load.")

    /// Under a reply: its suggestions' label, Copy, and ⋯ with Read Aloud, the saves (by how they went) and its usage.
    static let askNext = String(localized: "Ask next")
    static let copy = String(localized: "Copy message")
    static let more = String(localized: "More")
    static let readAloud = String(localized: "Read Aloud")
    static let stopReading = String(localized: "Stop Reading")
    static let preparingVoice = String(localized: "Getting the voice ready…")
    static let saving = String(localized: "Saving…")
    static let saveToKnowledge = String(localized: "Save to Knowledge")
    static let savedToKnowledge = String(localized: "Saved to Knowledge")
    static let saveFailed = String(localized: "Couldn’t save it to Knowledge. Try again.")
    static let saveAudio = String(localized: "Save Audio")
    static let savedAudio = String(localized: "Saved to Gallery › Audio")
    static let saveAudioFailed = String(localized: "Couldn’t save the audio. Try again.")
    static let turnUsage = String(localized: "Turn Usage")
    /// A saved answer's title when its first line has no words.
    static let savedAnswer = String(localized: "Saved answer")

    /// "7 sources".
    static func sources(_ count: Int) -> String {
        String(AttributedString(localized: "^[\(count) source](inflect: true)").characters)
    }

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
