import Bindings
import Client
import Foundation

extension Ability {
    init(_ value: Bindings.Ability) {
        switch value {
        case .tools: self = .tools
        case .thinking: self = .thinking
        }
    }

    var bindings: Bindings.Ability {
        switch self {
        case .tools: .tools
        case .thinking: .thinking
        }
    }
}

extension Capability {
    init(_ value: Bindings.Capability) {
        switch value {
        case .takes(let modality): self = .takes(Modality(modality))
        case .gives(let modality): self = .gives(Modality(modality))
        case .can(let ability): self = .can(Ability(ability))
        }
    }

    var bindings: Bindings.Capability {
        switch self {
        case .takes(let modality): .takes(modality: modality.bindings)
        case .gives(let modality): .gives(modality: modality.bindings)
        case .can(let ability): .can(ability: ability.bindings)
        }
    }
}

extension ShownCapabilities {
    init(_ value: Bindings.ShownCapabilities) {
        self.init(
            takes: value.takes.map { ShownModality(modality: Modality($0.modality), guessed: $0.guessed) },
            gives: value.gives.map { ShownModality(modality: Modality($0.modality), guessed: $0.guessed) },
            can: value.can.map { ShownAbility(ability: Ability($0.ability), guessed: $0.guessed) })
    }
}

extension CapabilityToggle {
    init(_ value: Bindings.CapabilityToggle) {
        self.init(capability: Capability(value.capability), on: value.on)
    }
}
