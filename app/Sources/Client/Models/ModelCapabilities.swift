import Foundation

/// What a model can do beyond its modalities.
public enum Ability: Sendable, Hashable, CaseIterable {
    case tools, thinking
}

/// One capability: a modality the model takes or gives, or an ability.
public enum Capability: Sendable, Hashable {
    case takes(Modality)
    case gives(Modality)
    case can(Ability)
}

/// A modality a model has, marked when it rests on a guess.
public struct ShownModality: Sendable, Hashable {
    public var modality: Modality
    public var guessed: Bool

    public init(modality: Modality, guessed: Bool = false) {
        self.modality = modality
        self.guessed = guessed
    }
}

/// An ability a model has, marked when it rests on a guess.
public struct ShownAbility: Sendable, Hashable {
    public var ability: Ability
    public var guessed: Bool

    public init(ability: Ability, guessed: Bool = false) {
        self.ability = ability
        self.guessed = guessed
    }
}

/// A model's capabilities in display order, as Rust decides them: takes → gives · can.
public struct ShownCapabilities: Sendable, Hashable {
    public var takes: [ShownModality]
    public var gives: [ShownModality]
    public var can: [ShownAbility]

    public init(takes: [ShownModality] = [], gives: [ShownModality] = [], can: [ShownAbility] = []) {
        self.takes = takes
        self.gives = gives
        self.can = can
    }
}

/// One correction a model's ⋯ menu offers, and whether the model has it now.
public struct CapabilityToggle: Sendable, Hashable {
    public var capability: Capability
    public var on: Bool

    public init(capability: Capability, on: Bool) {
        self.capability = capability
        self.on = on
    }
}
