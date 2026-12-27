import Foundation

public struct ModelChoice: Sendable, Hashable {
    public var value: String
    public var provider: String
    public var modelId: String
    public var label: String
    public var ready: Bool
    /// What it needs first when it can't run yet.
    public var step: SetupStep?
    /// The Hugging Face org that made it, for its icon; nil while Model Icons is off.
    public var maker: String?
    /// Its provider's logo tile; nil: the neutral server glyph.
    public var logo: String?
    public var profile: ModelProfile?
    /// What it takes, gives and can do, as Rust lists it.
    public var capabilities: ShownCapabilities

    public init(
        value: String,
        provider: String,
        modelId: String,
        label: String,
        ready: Bool,
        step: SetupStep? = nil,
        maker: String? = nil,
        logo: String? = nil,
        profile: ModelProfile? = nil,
        capabilities: ShownCapabilities = .init()
    ) {
        self.value = value
        self.provider = provider
        self.modelId = modelId
        self.label = label
        self.ready = ready
        self.step = step
        self.maker = maker
        self.logo = logo
        self.profile = profile
        self.capabilities = capabilities
    }

    /// The model it chooses.
    public var ref: ModelRef { ModelRef(provider: provider, model: modelId) }
}
