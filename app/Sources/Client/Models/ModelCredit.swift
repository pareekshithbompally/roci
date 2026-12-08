import Foundation

/// A model that did some work (a dictation's, later a meeting's), as Rust credits it: its provider and model, their
/// names, and what its logo tile is drawn from.
public struct ModelCredit: Sendable, Hashable {
    public var provider: String
    public var providerTitle: String
    public var model: String
    /// Its readable name.
    public var label: String
    /// Its provider's logo tile; nil: the tile follows the provider.
    public var logo: String?
    /// The Hugging Face org that made it; nil while Model Icons is off.
    public var maker: String?

    public init(
        provider: String, providerTitle: String, model: String, label: String, logo: String? = nil,
        maker: String? = nil
    ) {
        self.provider = provider
        self.providerTitle = providerTitle
        self.model = model
        self.label = label
        self.logo = logo
        self.maker = maker
    }
}
