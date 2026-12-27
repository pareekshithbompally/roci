import Foundation

public struct ModelChoiceGroup: Sendable, Hashable {
    public var provider: String
    /// The provider's name as the app shows it.
    public var title: String
    /// Where it runs; nil from a computer too old to say.
    public var kind: ProviderKind?
    /// The ready ones.
    public var choices: [ModelChoice]
    /// The ones that need a step first (a key, a download).
    public var needsSetup: [ModelChoice]

    public init(
        provider: String, title: String, kind: ProviderKind? = nil, choices: [ModelChoice],
        needsSetup: [ModelChoice] = []
    ) {
        self.provider = provider
        self.title = title
        self.kind = kind
        self.choices = choices
        self.needsSetup = needsSetup
    }
}
