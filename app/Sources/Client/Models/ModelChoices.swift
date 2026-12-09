import Foundation

/// A model picker's choices: each provider with its ready models and those that need setup.
public struct ModelChoices: Sendable, Hashable {
    public var groups: [ModelChoiceGroup]

    public init(groups: [ModelChoiceGroup]) {
        self.groups = groups
    }
}
