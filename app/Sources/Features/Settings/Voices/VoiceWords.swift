import Client
import Foundation
import UI

/// The words of the Voice pages (Rust sends the facts).
enum VoiceWords {
    static let title = String(localized: "Voice")

    /// Under a voice's name: the model that makes it, whose it is, its quality and its language.
    static func detail(_ voice: Voice, model: String? = nil) -> String? {
        let facts = [
            model.map { onDevice($0, voice: voice) }, origin(voice.origin), voice.detail,
            languages(voice.languages),
        ].compactMap(\.self)
        return facts.isEmpty ? nil : facts.joined(separator: MenuOption.factSeparator)
    }

    /// The downloaded model that makes a voice, named once when it is its own voice.
    private static func onDevice(_ model: String, voice: Voice) -> String {
        model == voice.name
            ? String(localized: "On-device model") : String(localized: "\(model), on-device model")
    }

    private static func origin(_ origin: VoiceOrigin) -> String? {
        switch origin {
        case .listed: nil
        case .own: String(localized: "Yours")
        case .typed: String(localized: "Not in Roci’s list")
        }
    }

    /// The one language it knows, or how many.
    static func languages(_ codes: [String]) -> String? {
        guard let first = codes.first else { return nil }
        return codes.count == 1 ? PersonalizationWords.language(first) : String(localized: "\(codes.count) languages")
    }

    /// Under a company's voices when it couldn't be asked again: how old they are.
    static func unrefreshed(_ list: VoiceList) -> String? {
        guard case .company(let fetchedAt?) = list.source else { return nil }
        let day = fetchedAt.formatted(.dateTime.day().month(.wide))
        return String(localized: "Couldn’t refresh. Voices as of \(day).")
    }

    /// The way to all of a maker's voices; this Mac's are named, as several makers share its section.
    static func all(_ count: Int, of maker: VoiceMaker) -> String {
        if maker.isDownloaded { return String(localized: "All \(maker.title) voices") }
        if maker == .mac { return String(localized: "All \(count) macOS voices") }
        return count > 1 ? String(localized: "All \(count) voices") : String(localized: "All voices")
    }

    static let chosen = String(localized: "Your voice")

    /// The chosen voice, once it isn't offered; without its name when that isn't known.
    static func gone(_ voice: Voice, from maker: VoiceMaker?) -> String {
        let name = voice.name.isEmpty ? chosen : String(localized: "“\(voice.name)”")
        return maker.map { String(localized: "\(name) is no longer offered by \($0.title). Choose another voice.") }
            ?? String(localized: "\(name) is no longer offered. Choose another voice.")
    }
}
