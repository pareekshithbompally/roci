import Client
import Foundation
import UI

/// The words and colours of Settings › Providers: Rust sends statuses and failures as facts; these are their sentences.
enum ProviderWords {
    static func status(_ provider: ProviderSetting) -> String {
        switch provider.status {
        case .notSetUp: String(localized: "Not set up")
        case .off: String(localized: "Off")
        case .needsKey: String(localized: "Needs key")
        case .needsBaseUrl: String(localized: "Needs address")
        case .cantConnect: String(localized: "Can’t connect")
        case .on: String(localized: "On")
        }
    }

    /// Ready ones green; ones not in use grey.
    static func tone(_ provider: ProviderSetting) -> StatusBadge.Tone {
        switch provider.status {
        case .on: .success
        case .needsKey, .needsBaseUrl: .warning
        case .cantConnect: .failure
        case .notSetUp, .off: .neutral
        }
    }

    /// It has the key and address it needs, so it can be asked.
    static func isReady(_ provider: ProviderSetting) -> Bool {
        ![.notSetUp, .needsKey, .needsBaseUrl].contains(provider.status)
    }

    /// What a provider that isn't ready is missing.
    static func missing(_ provider: ProviderSetting) -> String {
        provider.status == .needsBaseUrl
            ? String(localized: "Add the address of \(provider.title) first.")
            : String(localized: "Add your API key for \(provider.title) first.")
    }

    /// The Status row's badge for a testable provider.
    static func check(_ provider: ProviderSetting, testing: Bool) -> (String, StatusBadge.Tone) {
        if testing { return (String(localized: "Checking…"), .active) }
        guard isReady(provider) else { return (status(provider), tone(provider)) }
        guard let check = provider.check else { return (String(localized: "Not tested"), .neutral) }
        let when = check.at.formatted(.relative(presentation: .named))
        if check.ok {
            let count = check.models ?? 0
            let models = count == 1 ? String(localized: "1 model") : String(localized: "\(count) models")
            return (String(localized: "Connected · \(models) · tested \(when)"), .success)
        }
        return (String(localized: "Failed · tested \(when)"), .failure)
    }

    /// Why the last Test failed, as a sentence; nil when it didn't.
    static func failure(_ provider: ProviderSetting) -> String? {
        let title = provider.title
        return switch provider.check?.failure {
        case nil: nil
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

    /// The Connection section's footer: where its key comes from, then what to do next.
    static func connectionHelp(_ provider: ProviderSetting) -> String {
        [keyHelp(provider), nextStep(provider)].compactMap(\.self).joined(separator: " ")
    }

    private static func keyHelp(_ provider: ProviderSetting) -> String? {
        if provider.kind == .server {
            return String(
                localized:
                    "A server needs a key only if it was started with one. The base URL is its OpenAI-compatible address."
            )
        }
        return provider.keysUrl.map { keys in
            String(
                localized:
                    "The \(provider.title) API uses API keys for authentication. Visit your [API Keys](\(keys.absoluteString)) page to retrieve the API key you’ll use in your requests."
            )
        }
    }

    private static func nextStep(_ provider: ProviderSetting) -> String? {
        guard provider.kind != .server else { return nil }
        return switch provider.status {
        case .needsBaseUrl: String(localized: "Add the base URL and API key, then Test.")
        case .notSetUp, .needsKey: String(localized: "Add your API key, then Test.")
        case .off, .cantConnect, .on:
            provider.testable ? String(localized: "Checks your key by listing \(provider.title)’s models.") : nil
        }
    }
}
