import Foundation

/// Every failure a `BackendClient` call throws. `text` is the sentence the user reads; `detail` is the backend's
/// message, for logs and an expandable "details" only.
public struct ClientError: Error, Sendable, Hashable, LocalizedError {
    public var code: ErrorCode
    public var detail: String

    public init(code: ErrorCode, detail: String) {
        self.code = code
        self.detail = detail
    }

    /// The backend's code as it was sent; unknown codes become `.unknown`.
    public init(rawCode: String, detail: String) {
        self.init(code: ErrorCode(rawValue: rawCode) ?? .unknown, detail: detail)
    }

    public var errorDescription: String? { text }

    /// The sentence the user reads, keyed on the code.
    public var text: String {
        switch code {
        case .setupRequired:
            switch recovery {
            case .openSettings(.providers): String(localized: "Add an API key in Settings › Providers to continue.")
            case .openSettings(.integrations): String(localized: "Finish setting this up in Settings › Integrations.")
            default: String(localized: "Choose a model in Settings › Default Models to continue.")
            }
        case .unauthorized:
            String(localized: "The provider rejected the API key. Enter a new one in Settings › Providers.")
        case .network: String(localized: "Can't reach the provider. Check your connection and try again.")
        case .provider: String(localized: "The provider couldn't answer. Try again in a moment.")
        case .contextTooLong:
            String(
                localized:
                    "This conversation is too long for the model. Start a new chat or pick a model with a bigger window."
            )
        case .invalidOutput: String(localized: "The model's answer wasn't in the expected form. Try again.")
        case .toolFailed: String(localized: "A tool failed.")
        case .mcp: String(localized: "The MCP server failed or refused the request.")
        case .unavailable: String(localized: "This isn't available on this Mac.")
        case .notFound: String(localized: "It's no longer there.")
        case .checksumMismatch: String(localized: "The download was damaged and was deleted. Download it again.")
        case .keychain: String(localized: "Couldn't use the Keychain. Allow access when macOS asks, then try again.")
        case .cancelled: String(localized: "Stopped.")
        case .conflict, .constraint, .invalidInput, .database, .io, .internal, .unknown:
            String(localized: "Something went wrong.")
        }
    }

    /// What the UI offers with the error.
    public var recovery: Recovery {
        switch code {
        case .setupRequired:
            let detail = detail.lowercased()
            if detail.contains("key") { return .openSettings(.providers) }
            if detail.contains("hex") { return .openSettings(.integrations) }
            return .openSettings(.defaultModels)
        case .unauthorized: return .openSettings(.providers)
        case .network, .provider, .invalidOutput: return .retry
        case .mcp: return .openSettings(.mcp)
        case .checksumMismatch: return .downloadAgain
        case .keychain: return .allowKeychain
        case .contextTooLong, .toolFailed, .unavailable, .notFound, .conflict, .constraint, .invalidInput, .database,
            .io, .internal, .unknown, .cancelled:
            return .none
        }
    }

    /// Not an error state: the UI shows `text` as a setup prompt, not a failure.
    public var isSetupPrompt: Bool { code == .setupRequired }

    /// The user stopped it: the UI shows nothing.
    public var isCancellation: Bool { code == .cancelled }

    /// A bug or breakage the UI logs.
    public var isBug: Bool {
        [.conflict, .constraint, .invalidInput, .database, .io, .internal, .unknown].contains(code)
    }
}
