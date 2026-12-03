import Foundation

public struct ModelChoice: Sendable, Hashable {
    public var value: String
    public var provider: String
    public var modelId: String
    public var label: String
    public var ready: Bool
    public var hint: String?
    public var profile: ModelProfile?

    public init(
        value: String,
        provider: String,
        modelId: String,
        label: String,
        ready: Bool,
        hint: String? = nil,
        profile: ModelProfile? = nil
    ) {
        self.value = value
        self.provider = provider
        self.modelId = modelId
        self.label = label
        self.ready = ready
        self.hint = hint
        self.profile = profile
    }
}
