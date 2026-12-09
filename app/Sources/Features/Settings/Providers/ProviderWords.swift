import Client
import Foundation
import UI

/// The words and colours of Settings › Providers: Rust sends statuses, failures and features as facts; these are their
/// sentences (docs/adr/0007).
enum ProviderWords {
    static func status(_ provider: ProviderSetting) -> String {
        switch provider.status {
        case .off: String(localized: "Off")
        case .needsKey: String(localized: "Needs key")
        case .needsBaseUrl: String(localized: "Needs address")
        case .cantConnect: String(localized: "Can’t connect")
        case .on: String(localized: "On")
        case .notRunning: String(localized: "Not running")
        case .models(let count): count == 1 ? String(localized: "1 model") : String(localized: "\(count) models")
        case .unchecked: String(localized: "Checking…")
        }
    }

    /// Off and unsaved rows grey; ready ones green; a saved, active server that isn't running, or a provider that
    /// can't connect, asks for attention.
    static func tone(_ provider: ProviderSetting) -> StatusBadge.Tone {
        switch provider.status {
        case .on: .success
        case .models: provider.saved && provider.active ? .success : .neutral
        case .notRunning: provider.saved && provider.active ? .warning : .neutral
        case .needsKey, .needsBaseUrl: .warning
        case .cantConnect: .failure
        case .off, .unchecked: .neutral
        }
    }

    /// The Status row's badge for a testable provider.
    static func check(_ provider: ProviderSetting, testing: Bool) -> (String, StatusBadge.Tone) {
        if testing { return (String(localized: "Checking…"), .active) }
        if provider.status == .needsKey || provider.status == .needsBaseUrl {
            return (String(localized: "Not set up"), .neutral)
        }
        guard let check = provider.check else { return (String(localized: "Not tested"), .neutral) }
        let when = check.at.formatted(.relative(presentation: .named))
        if check.ok {
            let models = check.models ?? 0
            return (String(localized: "Connected · \(models) models · tested \(when)"), .success)
        }
        return (String(localized: "Failed · tested \(when)"), .failure)
    }

    /// Why the last Test failed, as a sentence.
    static func failure(_ failure: ConnectionFailure, title: String) -> String {
        switch failure {
        case .unauthorized: String(localized: "Authentication failed: API key is required or invalid for \(title)")
        case .forbidden: String(localized: "Access forbidden: Check your API key permissions for \(title)")
        case .notFound: String(localized: "Models endpoint not found for \(title). Check the base URL configuration.")
        case .network(let url):
            String(
                localized:
                    "Cannot connect to \(title) at \(url). Please check that the service is running and accessible.")
        case .other(let message): message
        }
    }

    /// The Connection section's footer: the key's help, then the failure or what to do next.
    static func connectionFooter(_ provider: ProviderSetting) -> String {
        var lines: [String] = []
        if let keys = provider.keysUrl {
            lines.append(
                String(
                    localized:
                        "The \(provider.title) API uses API keys for authentication. Visit your [API Keys](\(keys.absoluteString)) page to retrieve the API key you’ll use in your requests."
                ))
        }
        if let failure = provider.check?.failure {
            lines.append(Self.failure(failure, title: provider.title))
        } else if provider.status == .needsBaseUrl {
            lines.append(String(localized: "Add the base URL and API key, then Test."))
        } else if provider.status == .needsKey {
            lines.append(String(localized: "Add your API key, then Test."))
        } else if provider.testable {
            lines.append(String(localized: "Checks your key by listing \(provider.title)’s models."))
        }
        return lines.joined(separator: " ")
    }

    /// A model's features on one grey line (Vision · Tools · Thinking); nil when it reports none.
    static func features(_ shown: [ShownFeature]) -> String? {
        let names = shown.map { feature($0.feature) + ($0.guessed ? String(localized: " (estimated)") : "") }
        return names.isEmpty ? nil : names.joined(separator: " · ")
    }

    /// A model's features as the kit's icons: each feature's symbol and name, dimmed when guessed.
    static func icons(_ shown: [ShownFeature]) -> [FeatureIcons.Feature] {
        shown.map { .init(systemImage: symbol($0.feature), title: feature($0.feature), isGuessed: $0.guessed) }
    }

    static func symbol(_ feature: ModelFeature) -> String {
        switch feature {
        case .vision: "eye"
        case .audio: "waveform"
        case .video: "film"
        case .pdf: "doc"
        case .tools: "wrench.and.screwdriver"
        case .thinking: "brain"
        }
    }

    static func feature(_ feature: ModelFeature) -> String {
        switch feature {
        case .vision: String(localized: "Vision")
        case .audio: String(localized: "Audio input")
        case .video: String(localized: "Video input")
        case .pdf: String(localized: "PDF input")
        case .tools: String(localized: "Tool calling")
        case .thinking: String(localized: "Thinking")
        }
    }

    /// The features a user can correct from a model's ⋯ menu, in its order.
    static let correctable: [ModelFeature] = [.vision, .audio, .pdf, .tools, .thinking]
}
