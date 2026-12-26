import Foundation

/// A voice an engine speaks in.
public struct Voice: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    /// A quality note (Premium, Enhanced) where the system reports one.
    public var detail: String?
    /// The languages it is made for (`en-US`, `hi`); empty when its list doesn't say.
    public var languages: [String]
    public var origin: VoiceOrigin

    public init(
        id: String, name: String, detail: String? = nil, languages: [String] = [], origin: VoiceOrigin = .listed
    ) {
        self.id = id
        self.name = name
        self.detail = detail
        self.languages = languages
        self.origin = origin
    }
}

/// How a voice came to be listed.
public enum VoiceOrigin: Sendable, Hashable {
    case listed
    /// The user made it at the company.
    case own
    /// The user typed its id: it isn't in Roci's list.
    case typed
}

/// Who says which voices there are.
public enum VoiceSource: Sendable, Hashable {
    /// This Mac: all there are.
    case device
    /// Roci's own list, as the company has none to ask for: another id may work too.
    case builtIn
    /// The company, asked at `fetchedAt`; nil: not yet, so only its default is known.
    case company(fetchedAt: Date?)
}

/// The voices an engine speaks in, its default first.
public struct VoiceList: Sendable, Hashable {
    public var voices: [Voice]
    public var source: VoiceSource
    /// The chosen voice, when it is no longer offered: it is kept until the user picks another. No name: not known.
    public var gone: Voice?

    public init(voices: [Voice], source: VoiceSource, gone: Voice? = nil) {
        self.voices = voices
        self.source = source
        self.gone = gone
    }
}
