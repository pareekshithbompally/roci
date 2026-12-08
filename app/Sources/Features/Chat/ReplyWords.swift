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

    /// Under a reply that spent its turn's tool calls.
    static let callLimitReached = String(localized: "Stopped at the tool call limit.")
    static let continueLabel = String(localized: "Continue")
    /// What Continue sends: the next turn picks up where the capped one stopped, with a fresh limit.
    static let continueRequest = String(localized: "Continue looking into this.")

    /// "45 tokens/s".
    static func speed(_ tokensPerSecond: Double) -> String {
        String(localized: "\(Int(tokensPerSecond.rounded())) tokens/s")
    }
}
