import Foundation

public struct SpeechModelOption: Sendable, Hashable {
    public var provider: String
    /// Its provider's name, the menu group it shows under.
    public var providerTitle: String
    public var model: String
    public var label: String
    public var ready: Bool
    public var live: Bool
    /// What it needs first when it can't run yet.
    public var step: SetupStep?
    /// The Hugging Face org that made it, for its icon; nil while Model Icons is off.
    public var maker: String?
    /// Its provider's logo tile; nil: the neutral server glyph.
    public var logo: String?
    /// What it takes and gives, as Rust lists it.
    public var capabilities: ShownCapabilities
    /// How it takes names and terms.
    public var terms: TermsUse
    /// The audio leaves this Mac for its provider.
    public var sendsAudio: Bool

    public init(
        provider: String,
        providerTitle: String,
        model: String,
        label: String,
        ready: Bool,
        live: Bool,
        step: SetupStep? = nil,
        maker: String? = nil,
        logo: String? = nil,
        capabilities: ShownCapabilities = .init(),
        terms: TermsUse = .corrected,
        sendsAudio: Bool = false
    ) {
        self.provider = provider
        self.providerTitle = providerTitle
        self.model = model
        self.label = label
        self.ready = ready
        self.live = live
        self.step = step
        self.maker = maker
        self.logo = logo
        self.capabilities = capabilities
        self.terms = terms
        self.sendsAudio = sendsAudio
    }
}
