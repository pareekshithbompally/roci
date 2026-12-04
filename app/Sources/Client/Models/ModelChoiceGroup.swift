import Foundation

public struct ModelChoiceGroup: Sendable, Hashable {
    public var provider: String
    /// The provider's name as the app shows it.
    public var title: String
    public var choices: [ModelChoice]

    public init(
        provider: String,
        title: String,
        choices: [ModelChoice]
    ) {
        self.provider = provider
        self.title = title
        self.choices = choices
    }
}
