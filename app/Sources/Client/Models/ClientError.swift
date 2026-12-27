import Foundation

/// Every failure a `BackendClient` call throws.
public struct ClientError: Error, Sendable, Hashable, LocalizedError {
    public var code: ErrorCode
    public var detail: String
    /// What the user can do, as the backend set it where the failure was raised.
    public var meaning: RecoveryMeaning?

    public init(code: ErrorCode, detail: String, meaning: RecoveryMeaning? = nil) {
        self.code = code
        self.detail = detail
        self.meaning = meaning
    }

    /// The backend's code as it was sent; unknown codes become `.unknown`.
    public init(rawCode: String, detail: String, meaning: RecoveryMeaning? = nil) {
        self.init(code: ErrorCode(rawValue: rawCode) ?? .unknown, detail: detail, meaning: meaning)
    }

    public var errorDescription: String? { text }

    /// The sentence the user reads, keyed on the code.
    public var text: String {
        switch code {
        case .setupRequired:
            switch recovery {
            case .openSettings(.providers): String(localized: "Add an API key in Settings › Providers to continue.")
            case .openSettings(.integrations): String(localized: "Finish setting this up in Settings › Integrations.")
            case .openSettings(.personalization):
                String(
                    localized:
                        "Choose the languages you speak in Settings › Personalization › Speech & Vocabulary to continue."
                )
            default: String(localized: "Choose a model in Settings › Default Models to continue.")
            }
        case .unauthorized:
            String(localized: "The provider rejected the API key. Enter a new one in Settings › Providers.")
        case .network: String(localized: "Can't reach the provider. Check your connection and try again.")
        // The provider's own reason, as it wrote it (Rust reads it from the reply); a sentence of ours when it gave none.
        case .provider:
            detail.isEmpty ? String(localized: "The provider couldn't answer. Try again in a moment.") : detail
        case .providerSilent: String(localized: "The provider didn't answer in time. Try again, or pick another model.")
        case .rateLimited:
            detail.isEmpty
                ? String(localized: "The provider is limiting requests right now. Try again in a moment.") : detail
        case .emptyReply: String(localized: "The model didn't write an answer. Try again, or pick another model.")
        case .contextTooLong:
            String(
                localized:
                    "This is more than the model can read at once. Send less text or fewer files, or pick a model with a bigger window."
            )
        case .invalidOutput: String(localized: "The model's answer wasn't in the expected form. Try again.")
        case .toolFailed: String(localized: "A tool failed.")
        case .mcp: String(localized: "The MCP server failed or refused the request.")
        case .unavailable: String(localized: "This isn't available on this Mac.")
        case .invalidAddress: String(localized: "That isn't a valid address.")
        case .needsHttps:
            String(
                localized:
                    "A server on another computer needs an https:// address, such as the one tailscale serve gives it.")
        case .notFound: String(localized: "It's no longer there.")
        case .artifactChanged: String(localized: "This artifact changed while you were editing it.")
        case .checksumMismatch: String(localized: "The download was damaged and was deleted. Download it again.")
        case .keychain: String(localized: "Couldn't use the Keychain. Allow access when macOS asks, then try again.")
        case .newerData:
            String(localized: "Your data was saved by a newer version. Update to open it. Nothing was lost.")
        case .cancelled: String(localized: "Stopped.")
        case .micBusyMeeting: String(localized: "A recording is using the microphone.")
        case .micBusyDictation: String(localized: "A dictation is using the microphone.")
        case .micBusyConversation: String(localized: "A voice conversation is using the microphone.")
        case .inUse: String(localized: "A routine uses it.")
        case .missing: String(localized: "Something this routine needs is missing.")
        case .tooLate: String(localized: "The meeting had already started.")
        case .timeLimit: String(localized: "It took longer than the limit in Settings › General.")
        case .dailyLimit: String(localized: "Routines reached today's spending limit in Settings › General.")
        case .noTools: String(localized: "This routine's model can't use tools. Pick another model.")
        case .noWebSearch: String(localized: "This routine's model can't search the web. Pick another model.")
        case .interrupted: String(localized: "It was cut off twice before it could finish.")
        case .computerUnreachable:
            String(localized: "Can't reach your Mac. Check that it's awake, online and has the app open.")
        case .computerBusy: String(localized: "It’s recording, dictating or in a conversation.")
        case .voiceEnded: String(localized: "Voice ended")
        case .unpaired: String(localized: "Your Mac no longer knows this device. Pair it again.")
        case .pairingCodeSpent: String(localized: "This code was used or has expired. Show a new one on your Mac.")
        case .deviceOutdated: String(localized: "Update the app on this device to keep using it with your Mac.")
        case .computerOutdated, .unreadableAnswer:
            String(localized: "Update the app on your Mac to keep using it with this device.")
        case .pairingFailed: String(localized: "Pairing didn't finish. Show a new code on your Mac and try again.")
        case .badInvite: String(localized: "That isn't a pairing code from your Mac.")
        case .badDeviceKey: String(localized: "This device's pairing key can't be read. Pair it again.")
        case .conflict, .constraint, .invalidInput, .database, .io, .internal, .unknown:
            String(localized: "Something went wrong.")
        }
    }

    /// What the UI offers with the error.
    public var recovery: Recovery {
        switch meaning {
        case .addApiKey: return .openSettings(.providers)
        case .chooseModel: return .openSettings(.defaultModels)
        case .chooseLanguages: return .openSettings(.personalization)
        case .enableIntegration: return .openSettings(.integrations)
        case .retry: return .retry
        case .downloadAgain: return .downloadAgain
        case .allowKeychain: return .allowKeychain
        case nil: break
        }
        switch code {
        case .setupRequired: return .openSettings(.defaultModels)
        case .unauthorized: return .openSettings(.providers)
        case .network, .provider, .providerSilent, .rateLimited, .emptyReply, .invalidOutput,
            .computerUnreachable:
            return .retry
        case .mcp: return .openSettings(.mcp)
        case .checksumMismatch: return .downloadAgain
        case .keychain: return .allowKeychain
        case .contextTooLong, .toolFailed, .unavailable, .invalidAddress, .needsHttps, .notFound, .conflict,
            .artifactChanged, .constraint, .invalidInput, .database, .newerData,
            .io, .internal, .unknown, .cancelled, .micBusyMeeting, .micBusyDictation, .micBusyConversation,
            .inUse, .missing, .tooLate, .timeLimit, .dailyLimit, .noTools, .noWebSearch, .interrupted,
            .computerBusy, .voiceEnded, .unpaired, .pairingCodeSpent, .deviceOutdated, .computerOutdated,
            .pairingFailed, .badInvite, .badDeviceKey,
            .unreadableAnswer:
            return .none
        }
    }

    /// What has the microphone, when a recording or a dictation was refused for it.
    public var micHolder: MicHolder? {
        switch code {
        case .micBusyMeeting: .meeting
        case .micBusyDictation: .dictation
        case .micBusyConversation: .conversation
        default: nil
        }
    }

    /// The paired computer couldn't be asked, so nothing is known of what was asked for.
    public var isOutOfReach: Bool {
        [.computerUnreachable, .unpaired, .deviceOutdated, .computerOutdated].contains(code)
    }

    /// The user stopped it: the UI shows nothing.
    public var isCancellation: Bool { code == .cancelled }

    /// A bug or breakage the UI logs.
    public var isBug: Bool {
        [.conflict, .constraint, .invalidInput, .database, .io, .internal, .unknown].contains(code)
    }
}
