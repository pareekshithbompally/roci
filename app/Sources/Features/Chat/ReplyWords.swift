import Client
import Foundation
import UI

/// What a reply says about itself while it waits and once it is done: what is loading, how long the provider has been
/// silent, how fast the model wrote.
enum ReplyWords {
    static func loading(_ stage: StreamProgress.Stage) -> String {
        switch stage {
        case .weights: String(localized: "Loading the model…")
        case .draft: String(localized: "Loading the draft model…")
        case .projector: String(localized: "Loading the vision model…")
        }
    }

    /// "Waiting for Gemini", then "Waiting for Gemini · 12s" once a whole second has passed.
    static func waiting(for provider: String, since start: Date, at now: Date) -> String {
        let waiting =
            provider.isEmpty ? String(localized: "Waiting…") : String(localized: "Waiting for \(provider)…")
        let seconds = Int(now.timeIntervalSince(start))
        return seconds < 1 ? waiting : waiting + MenuOption.factSeparator + "\(seconds)s"
    }

    /// "45 tokens/s".
    static func speed(_ tokensPerSecond: Double) -> String {
        String(localized: "\(Int(tokensPerSecond.rounded())) tokens/s")
    }
}
