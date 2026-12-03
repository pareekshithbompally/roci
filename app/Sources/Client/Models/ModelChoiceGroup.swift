import Foundation

public struct ModelChoiceGroup: Sendable, Hashable {
    public var provider: String
    public var choices: [ModelChoice]

    public init(
        provider: String,
        choices: [ModelChoice]
    ) {
        self.provider = provider
        self.choices = choices
    }
}
