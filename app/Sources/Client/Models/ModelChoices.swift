import Foundation

public struct ModelChoices: Sendable, Hashable {
    public var groups: [ModelChoiceGroup]
    public var needsSetup: [ModelChoice]

    public init(
        groups: [ModelChoiceGroup],
        needsSetup: [ModelChoice]
    ) {
        self.groups = groups
        self.needsSetup = needsSetup
    }
}
